project(
  'dialect',
  version: '2.6.1',
  meson_version: '>= 0.60.0',
  default_options: [
    'warning_level=2',
  ],
)

i18n = import('i18n')
gnome = import('gnome')

base_id = 'app.drey.Dialect'

if get_option('profile') == 'development'
  profile = 'Devel'
  vcs_tag = run_command('git', 'rev-parse', '--short', 'HEAD').stdout().strip()
  if vcs_tag == ''
    version_suffix = '-devel'
  else
    version_suffix = '-@0@'.format(vcs_tag)
  endif
  application_id = '@0@.@1@'.format(base_id, profile)
  object_path = '/app/drey/Dialect/Devel/SearchProvider'
else
  profile = ''
  version_suffix = ''
  application_id = base_id
  object_path = '/app/drey/Dialect/SearchProvider'
endif

conf = configuration_data()
conf.set('APP_ID', application_id)
conf.set('object_path', object_path)

message('Looking for dependencies')
dependency('glib-2.0')
dependency('gstreamer-1.0', version: '>= 1.18')
dependency('gtk4', version: '>= 4.17.5')
dependency('gtksourceview-5')
dependency('libadwaita-1', version: '>= 1.7')
dependency('libsecret-1')
dependency('libsoup-3.0')
dependency('libspelling-1')

subdir('data')
subdir('rust')
subdir('po')

gnome.post_install(
  gtk_update_icon_cache: true,
  glib_compile_schemas: true,
  update_desktop_database: true,
)
