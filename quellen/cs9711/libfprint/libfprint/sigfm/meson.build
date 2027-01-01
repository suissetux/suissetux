
sigfm_sources = ['sigfm.cpp']

opencv = dependency('opencv4', 'opencv5', required: true)
doctest = dependency('doctest', required: false)
if not doctest.found()
  # Debian/Ubuntu ship doctest without a .pc file; it is header-only
  if meson.get_compiler('cpp').has_header('doctest/doctest.h')
    doctest = declare_dependency()
  endif
endif

libsigfm = static_library('sigfm',
        sigfm_sources,
        dependencies: [opencv],
)
sigfm_tests = executable('sigfm-tests', ['./tests.cpp'], dependencies: [doctest, opencv], link_with: [libsigfm])
