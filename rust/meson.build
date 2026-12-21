# Rust shell build and install.

cargo = find_program('cargo', required: true)
sh = find_program('sh', required: true)

rust_target_dir = join_paths(meson.current_build_dir(), 'target')
rust_localedir = join_paths(get_option('prefix'), get_option('localedir'))
rust_manifest = join_paths(meson.current_source_dir(), 'Cargo.toml')

dialect_rust = custom_target(
  'dialect-rust',
  output: 'dialect',
  console: true,
  build_by_default: true,
  build_always_stale: true,
  command: [
    sh,
    '-c',
    'DIALECT_APP_ID="$4" DIALECT_PROFILE="$5" DIALECT_VERSION="$6" DIALECT_LOCALEDIR="$7" cargo build --release --manifest-path "$1" --target-dir "$2" && cp "$2/release/dialect" "$3"',
    'sh',
    rust_manifest,
    rust_target_dir,
    '@OUTPUT@',
    application_id,
    profile,
    meson.project_version() + version_suffix,
    rust_localedir,
  ],
  install: true,
  install_dir: get_option('bindir'),
)

run_target(
  'run-rust',
  command: [dialect_rust],
)
