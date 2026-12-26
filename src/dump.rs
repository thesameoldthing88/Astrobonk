//! `--dev --dump-shaders DIR [--dump-at SECS]`, in a build with `--features dump-shaders` and in no
//! other: so many seconds after the start, every shader the game has had built is written down, with
//! its imports and its defs resolved, as plain WGSL, and beside them a list of who uses which. Then
//! it quits. `tools/dev/shaders.sh` shows them to the compiler of somebody else's computer.
//!
//! (By then everything a fight can show has been past the lens, in the title's first dark:
//! `curtain::company`. So the title alone has nearly all of them.)

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

/// What is written down has to be what a machine with nothing but DirectX 12 draws with. There no
/// shader can be handed a shelf of buffers, so Bevy paints its ordinary materials with another one
/// than it does here; and this build does without that shelf, too.
pub fn like_theirs(plugins: PluginGroupBuilder) -> PluginGroupBuilder {
    #[cfg(feature = "dump-shaders")]
    let plugins = {
        use bevy::render::settings::{RenderCreation, WgpuFeatures, WgpuSettings};
        let theirs = WgpuSettings { disabled_features: Some(WgpuFeatures::BUFFER_BINDING_ARRAY), ..default() };
        plugins.set(bevy::render::RenderPlugin { render_creation: RenderCreation::Automatic(theirs), ..default() })
    };
    plugins
}

pub struct DumpPlugin;

impl Plugin for DumpPlugin {
    #[allow(unused_variables)]
    fn build(&self, app: &mut App) {
        #[cfg(feature = "dump-shaders")]
        pen::build(app);
    }
}

#[cfg(feature = "dump-shaders")]
mod pen {
    use bevy::prelude::*;
    use bevy::render::render_resource::{PipelineCache, PipelineDescriptor};
    use bevy::render::renderer::{RenderAdapter, RenderDevice};
    use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};
    use bevy::shader::{PipelineCacheError, Shader, ShaderCache, ShaderCacheSource, ShaderDefVal, ValidateShader};
    use naga::back::wgsl;
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    use std::collections::HashMap;
    use std::io::Write;
    use std::sync::Mutex;

    /// Every shader there is, for the render world.
    #[derive(Resource, Default)]
    struct All(HashMap<AssetId<Shader>, Shader>);

    #[derive(Resource)]
    struct To {
        dir: String,
        at: f32,
    }

    /// What the cache below has put together last. (It hands it to a plain function, and that is this one.)
    static LAST: Mutex<String> = Mutex::new(String::new());

    fn written(_: &(), src: ShaderCacheSource, _: &ValidateShader) -> Result<(), PipelineCacheError> {
        *LAST.lock().unwrap() = match src {
            ShaderCacheSource::Naga(m) => match Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&m) {
                Ok(info) => wgsl::write_string(&m, &info, wgsl::WriterFlags::EXPLICIT_TYPES).unwrap_or_else(|e| format!("// CANNOT WRITE {e:?}")),
                Err(e) => format!("// INVALID {e:?}"),
            },
            ShaderCacheSource::Wgsl(s) => s,
            _ => "// SPIR-V".into(),
        };
        Ok(())
    }

    fn collect(mut all: ResMut<All>, shaders: Extract<Res<Assets<Shader>>>) {
        if shaders.len() != all.0.len() {
            all.0 = shaders.iter().map(|(id, s)| (id, s.clone())).collect();
        }
    }

    fn dump((all, to, cache): (Res<All>, Res<To>, Res<PipelineCache>), device: Res<RenderDevice>, adapter: Res<RenderAdapter>, mut since: Local<Option<std::time::Instant>>) {
        if since.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32() < to.at {
            return;
        }
        let dir = &to.dir;
        std::fs::create_dir_all(dir).expect("no folder for the shaders");
        // (what `PipelineCache` tells every shader about the machine)
        let global = ShaderDefVal::UInt("AVAILABLE_STORAGE_BUFFER_BINDINGS".into(), device.limits().max_storage_buffers_per_shader_stage);
        let mut mine: ShaderCache<(), ()> = ShaderCache::new(device.features(), adapter.get_downlevel_capabilities().flags, written);
        for (id, s) in &all.0 {
            let mut s = s.clone();
            s.shader_defs.push(global.clone());
            mine.set_shader(*id, s);
        }
        let mut list = std::fs::File::create(format!("{dir}/list.txt")).unwrap();
        let mut seen: HashMap<(AssetId<Shader>, String), String> = HashMap::new();
        let mut put = |id: AssetId<Shader>, defs: &[ShaderDefVal], n: usize| -> String {
            let count = seen.len();
            let file = seen.entry((id, format!("{defs:?}"))).or_insert_with(|| {
                LAST.lock().unwrap().clear();
                let got = mine.get(&(), n, id, defs);
                let from = all.0.get(&id).map(|s| s.import_path().module_name().to_string()).unwrap_or_default();
                let from: String = from.rsplit('/').next().unwrap_or("x").chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
                let file = format!("{count:03}_{from}.wgsl");
                let text = got.map_or_else(|e| format!("// FAILED {e:?}"), |_| LAST.lock().unwrap().clone());
                std::fs::write(format!("{dir}/{file}"), text).unwrap();
                file
            });
            file.clone()
        };
        // (an entry point nobody has named is the only one there is)
        let named = |n: &Option<std::borrow::Cow<'static, str>>| n.as_deref().unwrap_or("*").to_string();
        let mut count = 0;
        for (n, p) in cache.pipelines().enumerate() {
            count += 1;
            match &p.descriptor {
                PipelineDescriptor::RenderPipelineDescriptor(d) => {
                    let label = d.label.as_deref().unwrap_or("?").to_string();
                    let vertex = put(d.vertex.shader.id(), &d.vertex.shader_defs, n);
                    let (fragment, entry) = d.fragment.as_ref().map_or(("-".into(), "-".into()), |f| (put(f.shader.id(), &f.shader_defs, n), named(&f.entry_point)));
                    writeln!(list, "render\t{label}\t{vertex}\t{}\t{fragment}\t{entry}", named(&d.vertex.entry_point)).unwrap();
                }
                PipelineDescriptor::ComputePipelineDescriptor(d) => {
                    let label = d.label.as_deref().unwrap_or("?").to_string();
                    let file = put(d.shader.id(), &d.shader_defs, n);
                    writeln!(list, "compute\t{label}\t{file}\t{}\t-\t-", named(&d.entry_point)).unwrap();
                }
            }
        }
        println!("DUMPED {count} pipelines, {} shaders -> {dir}", seen.len());
        std::process::exit(0);
    }

    pub fn build(app: &mut App) {
        let after = |flag: &str| std::env::args().skip_while(|a| a != flag).nth(1);
        let Some(dir) = after("--dump-shaders").filter(|_| crate::dev_mode()) else { return };
        let at = after("--dump-at").and_then(|s| s.parse().ok()).unwrap_or(75.0);
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.insert_resource(To { dir, at }).init_resource::<All>().add_systems(ExtractSchedule, collect).add_systems(Render, dump.in_set(RenderSystems::Cleanup));
    }
}
