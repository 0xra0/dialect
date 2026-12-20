# Build/install the Rust shell instead of the Python launcher.
# Enabled with: meson setup builddir -Duse_rust_binary=true

cargo = find_program('cargo', required: true)
sh = find_program('sh', required: true)

rust_target_dir = join_paths(meson.current_build_dir(), 'target')
rust_manifest = join_paths(meson.current_source_dir(), 'Cargo.toml')

dialect_rust = custom_target(
  'dialect-rust',
  output: 'dialect',
  console: true,
  build_by_default: true,
  command: [
    sh,
    '-c',
    'DIALECT_APP_ID="$4" DIALECT_PROFILE="$5" DIALECT_VERSION="$6" cargo build --release --manifest-path "$1" --target-dir "$2" && cp "$2/release/dialect" "$3"',
    'sh',
    rust_manifest,
    rust_target_dir,
    '@OUTPUT@',
    application_id,
    profile,
    meson.project_version() + version_suffix,
  ],
  install: true,
  install_dir: get_option('bindir'),
)

run_target(
  'run-rust',
  command: [dialect_rust],
)
