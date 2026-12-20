# Build/install the Rust shell instead of the Python launcher.
# Enabled with: meson setup builddir -Duse_rust_binary=true

cargo = find_program('cargo', required: true)
sh = find_program('sh', required: true)

rust_target_dir = join_paths(meson.current_build_dir(), 'target')
rust_localedir = join_paths(get_option('prefix'), get_option('localedir'))
rust_manifest = join_paths(meson.current_source_dir(), 'Cargo.toml')

dialect_rust = custom_target(
  'dialect-rust',
  output: ['dialect', 'dialect-search-provider'],
  console: true,
  build_by_default: true,
  command: [
    sh,
    '-c',
    'DIALECT_APP_ID="$4" DIALECT_PROFILE="$5" DIALECT_VERSION="$6" DIALECT_LOCALEDIR="$8" cargo build --release --manifest-path "$1" --target-dir "$2" && cp "$2/release/dialect" "$3" && cp "$2/release/dialect-search-provider" "$7"',
    'sh',
    rust_manifest,
    rust_target_dir,
    '@OUTPUT0@',
    application_id,
    profile,
    meson.project_version() + version_suffix,
    '@OUTPUT1@',
    rust_localedir,
  ],
  install: true,
  install_dir: get_option('bindir'),
)

run_target(
  'run-rust',
  command: [dialect_rust[0]],
)

# GNOME Shell search provider integration.
search_provider_dir = join_paths(
  get_option('prefix'), get_option('datadir'), 'gnome-shell', 'search-providers'
)
search_service_dir = join_paths(
  get_option('prefix'), get_option('datadir'), 'dbus-1', 'services'
)

configure_file(
  input: join_paths(
    meson.current_source_dir(), '..', 'dialect', 'search_provider',
    'app.drey.Dialect.SearchProvider.ini',
  ),
  output: '@0@.SearchProvider.ini'.format(application_id),
  configuration: conf,
  install_dir: search_provider_dir,
)

search_service_conf = configuration_data()
search_service_conf.set('APP_ID', application_id)
search_service_conf.set('BINDIR', join_paths(get_option('prefix'), get_option('bindir')))
configure_file(
  input: 'app.drey.Dialect.SearchProvider.service.in',
  output: '@0@.SearchProvider.service'.format(application_id),
  configuration: search_service_conf,
  install_dir: search_service_dir,
)
