/*
 * Chipsailing CS9711Fingprint driver
 *
 * Modified based on driver vfs301* so keeping original notice:
 *
 * Copyright (c) 2011-2012 Andrej Krutak <dev@andree.sk>
 *
 * This library is free software; you can redistribute it and/or
 * modify it under the terms of the GNU Lesser General Public
 * License as published by the Free Software Foundation; either
 * version 2.1 of the License, or (at your option) any later version.
 *
 * This library is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
 * Lesser General Public License for more details.
 *
 * You should have received a copy of the GNU Lesser General Public
 * License along with this library; if not, write to the Free Software
 * Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston, MA 02110-1301 USA
 */

#define FP_COMPONENT "cs9711"

#include "drivers_api.h"
#include "cs9711.h"
#include "sigfm/sigfm.h"
#include <math.h>
#include <time.h>

G_DEFINE_TYPE (FpDeviceCs9711, fpi_device_cs9711, FP_TYPE_IMAGE_DEVICE)

#define CS9711_SENSOR_WIDTH 34
#define CS9711_SENSOR_HEIGHT 236

#define CS9711_DEFAULT_WAIT_TIMEOUT 300
#define CS9711_DEFAULT_RESET_SLEEP  750
#define CS9711_MAX_SCAN_RETRIES     3
#define CS9711_MAX_INIT_DRAINS      4

/* Empty-frame filter, measured on real hardware (2026-12-21): after the
 * device was idle the first scan often returns instantly with a stale,
 * featureless frame (sd 2.4, 0 keypoints) which then fails matching.
 * Real finger frames: sd 47..99, keypoints 56..166. */
#define CS9711_BLANK_MAX_SD         15.0
#define CS9711_BLANK_MIN_KEYPOINTS  20
#define CS9711_MAX_BLANK_FRAMES     20

#define CS9711_SEND_ENDPOINT    0x01
#define CS9711_RECEIVE_ENDPOINT 0x81

#define CS9711_FP_CMD_LEN_1    8
#define CS9711_FP_RECV_LEN_1   8000
#define CS9711_FP_RECV_LEN_2   24
#define CS9711_FP_RECV_LEN_MAX CS9711_FP_RECV_LEN_1

#define CS9711_FP_CMD_TYPE_INIT  1
#define CS9711_FP_CMD_TYPE_RESET 2
#define CS9711_FP_CMD_TYPE_SCAN  4

#define CS9711_FP_CMD_STATE_RESULT_EXPECTED { 0xea, 0x01, 0x62, 0xa0, 0x00, 0x00, 0xc3, 0xea }


/************************** GENERIC STUFF *************************************/

/** If error isn't NULL then fail the ssm or move it to the next state */
static void
m_util_fail_if_error_or_next (FpiSsm *ssm, GError *error)
{
  if (error)
    fpi_ssm_mark_failed (ssm, error);
  else
    fpi_ssm_next_state (ssm);
}

/** Synchroneous USB bulk write OUT helper*/
static void
usb_send_out_sync (FpDevice *dev, guint8 type, GError **error)
{
  GError *err = NULL;

  guint8 *data = g_malloc0(CS9711_FP_CMD_LEN_1);

  data[0] = data[CS9711_FP_CMD_LEN_1 - 1] = 0xEA;
  data[1] = data[CS9711_FP_CMD_LEN_1 - 2] = type;

  g_autoptr(FpiUsbTransfer) transfer = NULL;

  transfer = fpi_usb_transfer_new (FP_DEVICE (dev));
  transfer->short_is_error = FALSE;
  fpi_usb_transfer_fill_bulk_full (transfer, CS9711_SEND_ENDPOINT, (guint8 *) data, CS9711_FP_CMD_LEN_1, g_free);
  fpi_usb_transfer_submit_sync (transfer, CS9711_DEFAULT_WAIT_TIMEOUT, &err);
  if (err)
    {
      g_warning ("Error while sending command 0x%X, continuing anyway: %s", type, err->message);
      g_propagate_error (error, err);
    }
  else
    fp_dbg("Sent command 0x%X", type);
}

/** Asynchroneous USB bulk write IN helper */
static void
usb_read_in (FpDevice *dev,
             FpiSsm *ssm,
             gsize length,
             gboolean short_is_error,
             guint timeout_in_ms,
             FpiUsbTransferCallback callback,
             gpointer user_data)
{
  FpiUsbTransfer *transfer = NULL;
  fp_dbg("Reading %lu bytes", length);
  // If the response is larger than the buffer, then the usb helpers
  // error before. The reader doesn't seem to care about requestend
  // length, and occasionally answers out of sequence with an invalid
  // data size. So just request the max expected, and deal with errors
  // in the callback. For the same reason, cannot use short_is_error
  // facility
  length = CS9711_FP_RECV_LEN_MAX;
  short_is_error = FALSE;
  transfer = fpi_usb_transfer_new (FP_DEVICE (dev));
  transfer->short_is_error = short_is_error;
  transfer->ssm = ssm;
  fpi_usb_transfer_fill_bulk (transfer, CS9711_RECEIVE_ENDPOINT, length);
  fpi_usb_transfer_submit (transfer, timeout_in_ms,
                           FPI_DEVICE_CS9711 (dev)->cancellable,
                           callback, user_data);
}

/************************** INIT SSM *************************************/

static void
m_init_read_cb_check_expected (FpiUsbTransfer *transfer,
                               FpDevice       *dev,
                               gpointer        user_data_is_ignore_mismatch_if_non_null,
                               GError         *error)
{
  const guint8 expected[] = CS9711_FP_CMD_STATE_RESULT_EXPECTED;

  g_assert(CS9711_FP_CMD_LEN_1 == sizeof(expected));
  g_assert(transfer->ssm != NULL);

  if (error)
    {
      fp_err ("Read failed: %s, aborting", error->message);
      fpi_ssm_mark_failed(transfer->ssm, error);
    }
  else
    {
      fp_dbg ("Read %lu of requested %lu", transfer->actual_length, transfer->length);
      FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (dev);

      if (transfer->actual_length != CS9711_FP_CMD_LEN_1 &&
          self->init_drains < CS9711_MAX_INIT_DRAINS)
        {
          /* Leftover image data from an aborted scan is still queued in the
           * sensor (seen as 8000/24 byte reads). Discard it and read again. */
          self->init_drains++;
          fp_warn ("Init: discarding %lu bytes of stale data (%u/%u)",
                   transfer->actual_length, self->init_drains, CS9711_MAX_INIT_DRAINS);
          usb_read_in (dev, transfer->ssm, CS9711_FP_CMD_LEN_1, FALSE,
                       CS9711_DEFAULT_WAIT_TIMEOUT, m_init_read_cb_check_expected,
                       user_data_is_ignore_mismatch_if_non_null);
        }
      else if (transfer->actual_length != CS9711_FP_CMD_LEN_1)
        {
          fp_err ("Error; expected %lu bytes but got %lu, failing", (gsize)CS9711_FP_CMD_LEN_1, transfer->actual_length);
          error = g_error_new (FP_DEVICE_ERROR, FP_DEVICE_ERROR_PROTO,
                               "Init: expected %lu bytes but got %lu",
                               (gsize)CS9711_FP_CMD_LEN_1, transfer->actual_length);
          fpi_ssm_mark_failed (transfer->ssm, error);
        }
      else if (memcmp (transfer->buffer, expected, CS9711_FP_CMD_LEN_1)) {
        if (!user_data_is_ignore_mismatch_if_non_null) {
          fp_warn ("Error; got different state response than expected, but don't understand it anyway, continuing");
        }
        fpi_ssm_next_state(transfer->ssm);
      }
      else
        {
          fp_dbg ("Init response valid");
          fpi_ssm_next_state(transfer->ssm);
        }
    }
}

enum {
  M_INIT_STATE_SEND_INI_QUERY = 0,
  M_INIT_STATE_RECOVER_READ_IGNORED,
  M_INIT_STATE_RECOVER_SEND_RESET,
  M_INIT_STATE_RECOVER_READ_IGNORED_RESET,
  M_INIT_STATE_RECOVER_SEND_INIT,
  M_INIT_STATE_RECEIVE_STATUS,
  M_INIT_STATE_COUNT,
};

/* Exec init sequential state machine */
static void
m_init_state (FpiSsm *ssm, FpDevice *_dev)
{
  FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (_dev);
  GError *error = NULL;

  switch (fpi_ssm_get_cur_state (ssm))
    {
    case M_INIT_STATE_SEND_INI_QUERY:
      usb_send_out_sync (_dev, CS9711_FP_CMD_TYPE_INIT, &error);
      if (error)
        {
          fp_dbg("Error details: '%s', quark: %u code: %d", error->message, error->domain, error->code);
          // if (g_error_matches (error, G_USB_DEVICE_ERROR, G_USB_DEVICE_ERROR_TIMED_OUT))
          if (error->code == G_USB_DEVICE_ERROR_TIMED_OUT && error->domain == G_USB_DEVICE_ERROR)
            fpi_ssm_next_state (ssm);
          else
            fpi_ssm_mark_failed (ssm, error);
        }
      else
        fpi_ssm_jump_to_state (ssm, M_INIT_STATE_RECEIVE_STATUS);
      break;

    case M_INIT_STATE_RECOVER_READ_IGNORED:
      fp_warn("Send operation had a timeout. Switching to reset procedure. Ignore next message about the result not matching the expected data.");
      usb_read_in (_dev, ssm, CS9711_FP_CMD_LEN_1, FALSE, CS9711_DEFAULT_WAIT_TIMEOUT, m_init_read_cb_check_expected, NULL);
      break;

    case M_INIT_STATE_RECOVER_SEND_RESET:
      usb_send_out_sync (_dev, CS9711_FP_CMD_TYPE_RESET, &error);
      m_util_fail_if_error_or_next (ssm, error);
      break;

    case M_INIT_STATE_RECOVER_READ_IGNORED_RESET:
      fp_warn("Send operation had a timeout. Switching to reset procedure.");
      usb_read_in (_dev, ssm, CS9711_FP_CMD_LEN_1, FALSE, CS9711_DEFAULT_WAIT_TIMEOUT, m_init_read_cb_check_expected, self);
      break;

    case M_INIT_STATE_RECOVER_SEND_INIT:
      usb_send_out_sync (_dev, CS9711_FP_CMD_TYPE_INIT, &error); // Do not reuse state to only try reset once
      m_util_fail_if_error_or_next (ssm, error);
      break;

    case M_INIT_STATE_RECEIVE_STATUS:
      usb_read_in (_dev, ssm, CS9711_FP_CMD_LEN_1, TRUE, CS9711_DEFAULT_WAIT_TIMEOUT, m_init_read_cb_check_expected, NULL);
      break;

    default:
      g_assert_not_reached ();
    }
  // cs9711_proto_init (self);

  // fpi_ssm_mark_completed (ssm);
}

/* TRUE once after every system sleep. CLOCK_BOOTTIME keeps running while the
 * machine sleeps and CLOCK_MONOTONIC does not, so their difference grows by
 * the time slept. */
static gboolean
m_system_slept (void)
{
  static gint64 seen_ms = 0;
  struct timespec boot, mono;
  gint64 slept_ms;

  if (clock_gettime (CLOCK_MONOTONIC, &mono) || clock_gettime (CLOCK_BOOTTIME, &boot))
    return FALSE;

  slept_ms = (gint64) (boot.tv_sec - mono.tv_sec) * 1000 + (boot.tv_nsec - mono.tv_nsec) / 1000000;
  if (slept_ms - seen_ms < 300)
    return FALSE;

  seen_ms = slept_ms;
  return TRUE;
}

static void m_init_start (FpDeviceCs9711 *self);

/* Complete init sequential state machine */
static void
m_init_complete (FpiSsm *ssm, FpDevice *dev, GError *error)
{
  FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (dev);

  /* A sensor that does not answer (seen after system sleep) only comes back
   * with a USB reset. Try that once before giving up. */
  if (error && self->init_resets == 0 &&
      !g_error_matches (error, G_IO_ERROR, G_IO_ERROR_CANCELLED))
    {
      g_autoptr(GError) reset_error = NULL;

      self->init_resets++;
      fp_warn ("Init failed (%s), resetting the sensor", error->message);
      if (g_usb_device_reset (fpi_device_get_usb_device (dev), &reset_error))
        {
          g_error_free (error);
          self->init_drains = 0;
          m_init_start (self);
          return;
        }
      fp_warn ("USB reset failed: %s", reset_error->message);
    }

  fpi_image_device_activate_complete (FP_IMAGE_DEVICE (dev), error);
}

static void
m_init_start (FpDeviceCs9711 *self)
{
  fpi_ssm_start (fpi_ssm_new (FP_DEVICE (self), m_init_state, M_INIT_STATE_COUNT), m_init_complete);
}

/************************** SCAN SSM *************************************/

enum {
  M_SCAN_INIT_SLEEP = 0,
  M_SCAN_INIT_READ,
  M_SCAN_WAIT_FOR_READ_TO_COMPLETE,
  M_SCAN_GET_IMAGE_TAIL,
  M_SCAN_SEND_POST_SCAN,
  M_SCAN_IMAGE_COMPLETE,
  M_SCAN_STATE_COUNT,
};

static const gpointer M_SCAN_READ_CB_BULK_UD_FIRST_BLOCK = (gpointer)1;
static const gpointer M_SCAN_READ_CB_BULK_UD_SECOND_BLOCK = (gpointer)2;

/* Read into FpDeviceCs9711->image_buffer if one of the two expected chunk sizes */
static void
m_scan_read_cb_bulk (FpiUsbTransfer *transfer,
                     FpDevice       *dev,
                     gpointer        user_data,
                     GError         *error)
{
  FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (dev);

  g_assert (transfer->ssm != NULL);

  gsize expected_size = 0;
  gpointer offset = NULL;

  g_assert (FALSE
    || user_data == M_SCAN_READ_CB_BULK_UD_FIRST_BLOCK
    || user_data == M_SCAN_READ_CB_BULK_UD_SECOND_BLOCK
  );

  if (user_data == M_SCAN_READ_CB_BULK_UD_FIRST_BLOCK)
    {
      expected_size = CS9711_FP_RECV_LEN_1;
      offset = self->image_buffer;
    }
  else if (user_data == M_SCAN_READ_CB_BULK_UD_SECOND_BLOCK)
    {
      expected_size = CS9711_FP_RECV_LEN_2;
      offset = self->image_buffer + CS9711_FP_RECV_LEN_1;
    }
  else
    g_assert_not_reached ();

  if (error)
    {
      fp_err ("Read failed: %s, aborting", error->message);
      fpi_ssm_mark_failed (transfer->ssm, error);
    }
  else
    {
      if (transfer->actual_length != expected_size)
        {
          fp_dbg("\tSkipping buffer print - got %lu bytes, expected %lu", transfer->actual_length, expected_size);
          error = g_error_new (FP_DEVICE_ERROR, FP_DEVICE_ERROR_DATA_INVALID, "expected %lu bytes but got %lu, can't continue", expected_size, transfer->actual_length);
          fpi_ssm_mark_failed (transfer->ssm, error);
        }
      else {
        memcpy (offset, transfer->buffer, expected_size);
        fpi_ssm_next_state (transfer->ssm);
      }
    }
}

/* TRUE if the captured frame carries no usable fingerprint */
static gboolean
m_scan_frame_is_blank (FpDeviceCs9711 *self)
{
  const gsize n = CS9711_FRAME_SIZE;
  double sum = 0, sq = 0, sd;
  SigfmImgInfo *info;
  int kp = 0;

  for (gsize i = 0; i < n; i++)
    {
      double v = self->image_buffer[i];
      sum += v;
      sq += v * v;
    }
  sd = sqrt (MAX (0.0, sq / n - (sum / n) * (sum / n)));

  if (sd >= CS9711_BLANK_MAX_SD)
    {
      /* Same pixel layout as m_scan_submit_image */
      g_autofree guint8 *pix = g_malloc (CS9711_WIDTH * CS9711_HEIGHT);

      for (gsize y = 0; y < CS9711_SENSOR_HEIGHT; y++)
        for (gsize x = 0; x < CS9711_SENSOR_WIDTH; x++)
          pix[(y / 2) * CS9711_WIDTH + x * 2 + y % 2] =
            self->image_buffer[y * CS9711_SENSOR_WIDTH + x];

      info = sigfm_extract (pix, CS9711_WIDTH, CS9711_HEIGHT);
      if (info)
        {
          kp = sigfm_keypoints_count (info);
          sigfm_free_info (info);
        }
    }

  fp_dbg ("Frame quality: wait_ms=%" G_GINT64_FORMAT " mean=%.1f sd=%.1f keypoints=%d",
          (g_get_monotonic_time () - self->scan_sent_us) / 1000, sum / n, sd, kp);

  return sd < CS9711_BLANK_MAX_SD || kp < CS9711_BLANK_MIN_KEYPOINTS;
}

static int
m_scan_submit_image (FpiSsm        *ssm,
                     FpImageDevice *dev)
{
  FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (dev);
  FpImage *img;

  img = fp_image_new (CS9711_WIDTH, CS9711_HEIGHT);
  if (img == NULL)
    return 1;

  for (gsize y = 0; y < CS9711_SENSOR_HEIGHT; y++)
    for (gsize x = 0; x < CS9711_SENSOR_WIDTH; x++) {
      gsize dy = y / 2;
      gsize dx = x * 2 + y % 2;
      img->data[dy * CS9711_WIDTH + dx] = self->image_buffer[y * CS9711_SENSOR_WIDTH + x];
    }

  img->flags = FPI_IMAGE_PARTIAL;


  fpi_image_device_image_captured (dev, img);

  return 0;
}

/* Exec scan sequential state machine */
static void
m_scan_state (FpiSsm *ssm, FpDevice *_dev)
{
  FpImageDevice *image_device = FP_IMAGE_DEVICE (_dev);
  GError *error = NULL;

  switch (fpi_ssm_get_cur_state (ssm))
    {
    case M_SCAN_INIT_SLEEP:
      fpi_ssm_next_state_delayed (ssm, CS9711_DEFAULT_RESET_SLEEP);
      break;

    case M_SCAN_INIT_READ:
      if (FPI_DEVICE_CS9711 (_dev)->deactivating)
        {
          fpi_ssm_mark_failed (ssm, g_error_new_literal (G_IO_ERROR, G_IO_ERROR_CANCELLED,
                                                         "Deactivation requested"));
          break;
        }
      usb_read_in (_dev, ssm, CS9711_FP_RECV_LEN_1, FALSE, 0, m_scan_read_cb_bulk, M_SCAN_READ_CB_BULK_UD_FIRST_BLOCK);
      usb_send_out_sync (_dev, CS9711_FP_CMD_TYPE_SCAN, &error);
      FPI_DEVICE_CS9711 (_dev)->scan_sent_us = g_get_monotonic_time ();
      fpi_image_device_report_finger_status (image_device, TRUE);
      m_util_fail_if_error_or_next (ssm, error);
      break;

    case M_SCAN_WAIT_FOR_READ_TO_COMPLETE:
      /* Wait for usb_read_in's callback m_scan_read_cb_bulk to advance the state */
      break;

    case M_SCAN_GET_IMAGE_TAIL:
      usb_read_in (_dev, ssm, CS9711_FP_RECV_LEN_2, TRUE, CS9711_DEFAULT_WAIT_TIMEOUT, m_scan_read_cb_bulk, M_SCAN_READ_CB_BULK_UD_SECOND_BLOCK);
      break;

    case M_SCAN_SEND_POST_SCAN:
      usb_send_out_sync (_dev, CS9711_FP_CMD_TYPE_RESET, &error);
      m_util_fail_if_error_or_next (ssm, error);
      break;

    case M_SCAN_IMAGE_COMPLETE:
      {
        FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (_dev);

        if (m_scan_frame_is_blank (self))
          {
            if (++self->blank_frames > CS9711_MAX_BLANK_FRAMES)
              {
                self->blank_frames = 0;
                fpi_ssm_mark_failed (ssm, g_error_new_literal (FP_DEVICE_ERROR,
                                                               FP_DEVICE_ERROR_DATA_INVALID,
                                                               "Sensor keeps returning empty frames"));
                break;
              }
            fp_dbg ("Discarding empty frame (%u), rescanning", self->blank_frames);
            /* Sensor was already reset in M_SCAN_SEND_POST_SCAN */
            fpi_ssm_jump_to_state (ssm, M_SCAN_INIT_SLEEP);
            break;
          }
        self->blank_frames = 0;
      }
      m_scan_submit_image (ssm, image_device);
      fpi_image_device_report_finger_status (image_device, FALSE);
      fpi_ssm_mark_completed (ssm);
      break;

    default:
      g_assert_not_reached ();
    }
}

static void m_scan_start (FpDeviceCs9711 *self);

/* Scan SSM finished: complete a pending deactivation, retry transient
 * protocol hiccups, or report real errors instead of dropping them. */
static void
m_scan_complete (FpiSsm *ssm, FpDevice *dev, GError *error)
{
  FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (dev);
  FpImageDevice *image_device = FP_IMAGE_DEVICE (dev);

  self->scan_ssm = NULL;

  if (self->deactivating)
    {
      g_clear_error (&error);
      self->deactivating = FALSE;
      g_clear_object (&self->cancellable);
      fpi_image_device_deactivate_complete (image_device, NULL);
      return;
    }

  if (!error)
    {
      self->scan_retries = 0;
      return;
    }

  if (g_error_matches (error, G_IO_ERROR, G_IO_ERROR_CANCELLED))
    {
      g_error_free (error);
      return;
    }

  if ((g_error_matches (error, FP_DEVICE_ERROR, FP_DEVICE_ERROR_DATA_INVALID) ||
       g_error_matches (error, FP_DEVICE_ERROR, FP_DEVICE_ERROR_PROTO)) &&
      self->scan_retries < CS9711_MAX_SCAN_RETRIES)
    {
      GError *reset_error = NULL;

      self->scan_retries++;
      fp_warn ("Scan failed (%s), resetting sensor and retrying (%u/%u)",
               error->message, self->scan_retries, CS9711_MAX_SCAN_RETRIES);
      g_error_free (error);
      usb_send_out_sync (dev, CS9711_FP_CMD_TYPE_RESET, &reset_error);
      g_clear_error (&reset_error);
      m_scan_start (self);
      return;
    }

  self->scan_retries = 0;
  fpi_image_device_report_finger_status (image_device, FALSE);
  fpi_image_device_session_error (image_device, error);
}

static void
m_scan_start (FpDeviceCs9711 *self)
{
  g_return_if_fail (self->scan_ssm == NULL);
  self->scan_ssm = fpi_ssm_new (FP_DEVICE (self), m_scan_state, M_SCAN_STATE_COUNT);
  fpi_ssm_start (self->scan_ssm, m_scan_complete);
}

/************************** ImageDevice impl. *************************************/

/* Activate device */
static void
dev_activate (FpImageDevice *dev)
{
  FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (dev);

  g_clear_object (&self->cancellable);
  self->cancellable = g_cancellable_new ();
  self->deactivating = FALSE;
  self->scan_retries = 0;
  self->blank_frames = 0;
  self->init_drains = 0;
  self->init_resets = 0;

  m_init_start (self);
}

/* Deactivate device */
static void
dev_deactivate (FpImageDevice *dev)
{
  FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (dev);

  if (self->scan_ssm)
    {
      /* Completed from m_scan_complete once the pending read is cancelled */
      self->deactivating = TRUE;
      g_cancellable_cancel (self->cancellable);
      return;
    }

  g_clear_object (&self->cancellable);
  fpi_image_device_deactivate_complete (dev, NULL);
}

static void
dev_change_state (FpImageDevice *dev, FpiImageDeviceState state)
{
  FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (dev);

  if (state != FPI_IMAGE_DEVICE_STATE_AWAIT_FINGER_ON)
    return;

  if (self->scan_ssm)
    {
      fp_dbg ("Scan already running, not starting another one");
      return;
    }

  /* Start a capture operation. */
  m_scan_start (self);
}

static void
dev_open (FpImageDevice *dev)
{
  FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (dev);
  GError *error = NULL;

  /* After system sleep the sensor may still be in the middle of the scan that
   * was cancelled, or have lost its calibration. Start from a clean state. */
  if (m_system_slept ())
    {
      g_autoptr(GError) reset_error = NULL;

      if (g_usb_device_reset (fpi_device_get_usb_device (FP_DEVICE (dev)), &reset_error))
        fp_dbg ("Sensor reset after system sleep");
      else
        fp_warn ("USB reset after system sleep failed: %s", reset_error->message);
    }

  /* Claim usb interface */
  if (!g_usb_device_claim_interface (fpi_device_get_usb_device (FP_DEVICE (dev)), 0, 0, &error))
    fp_warn ("Could not claim USB interface: %s", error ? error->message : "unknown");

  /* Initialize private structure */
  memset(self->image_buffer, 0, CS9711_FRAME_SIZE);

  /* Notify open complete */
  fpi_image_device_open_complete (dev, error);
}

static void
dev_close (FpImageDevice *dev)
{
  GError *error = NULL;

  /* Release usb interface */
  g_usb_device_release_interface (fpi_device_get_usb_device (FP_DEVICE (dev)),
                                  0, 0, &error);

  /* Notify close complete */
  fpi_image_device_close_complete (dev, error);
}

/* Usb id table of device */
static const FpIdEntry id_table[] = {
  { .vid = 0x2541,  .pid = 0x0236, },
  { .vid = 0x2541,  .pid = 0x9711, },
  { .vid = 0, .pid = 0, .driver_data = 0 },
};

static void
fpi_device_cs9711_init (FpDeviceCs9711 *self)
{
}

static void
fpi_device_cs9711_finalize (GObject *object)
{
  FpDeviceCs9711 *self = FPI_DEVICE_CS9711 (object);

  g_clear_object (&self->cancellable);
  G_OBJECT_CLASS (fpi_device_cs9711_parent_class)->finalize (object);
}

static void
fpi_device_cs9711_class_init (FpDeviceCs9711Class *klass)
{
  FpDeviceClass *dev_class = FP_DEVICE_CLASS (klass);
  FpImageDeviceClass *img_class = FP_IMAGE_DEVICE_CLASS (klass);

  G_OBJECT_CLASS (klass)->finalize = fpi_device_cs9711_finalize;

  g_assert ((CS9711_FRAME_SIZE) == (CS9711_FP_RECV_LEN_1 + CS9711_FP_RECV_LEN_2));

  dev_class->id = "cs9711";
  dev_class->full_name = "Chipsailing CS9711Fingprint";
  dev_class->type = FP_DEVICE_TYPE_USB;
  dev_class->id_table = id_table;
  dev_class->scan_type = FP_SCAN_TYPE_PRESS;
  dev_class->nr_enroll_stages = 20;
  /* The sensor detects the touch by itself and only takes an image then, so
   * waiting does not heat it up. Without this libfprint would refuse it after
   * about three minutes on the lock screen. */
  dev_class->temp_hot_seconds = -1;

  img_class->algorithm = FPI_PRINT_SIGFM;
  img_class->img_open = dev_open;
  img_class->img_close = dev_close;
  img_class->activate = dev_activate;
  img_class->deactivate = dev_deactivate;
  img_class->change_state = dev_change_state;

  //TODO: Makes very marginal improvement, stick with default in case
  //      it changes with a better implementation in the future
  // img_class->bz3_threshold = 24;

  /* SIGFM match threshold, measured on real hardware (2026-12-21):
   * impostor fingers scored 0 in 300/300 comparisons, misplaced genuine
   * touches scored <= 17, accepted genuine touches 176..5301.
   * The libfprint default (40) is a bozorth3 value; 80 keeps >4x margin
   * above noise and >2x below the weakest genuine match. */
  img_class->score_threshold = 80;

  img_class->img_width = CS9711_WIDTH;
  img_class->img_height = CS9711_HEIGHT;
}
