//! Ein Kamerapuffer pro Viewer und ein unveränderlicher Instanzpuffer pro Block.
use super::*;
use crate::gpu::{geometriepuffer, Uniform};
use bytemuck::{Pod, Zeroable};
use eframe::{egui_wgpu as bridge, wgpu as w};
use std::sync::OnceLock;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instanz {
    a: [f32; 3],
    radius: f32,
    b: [f32; 3],
    id: u32,
    rgb: u32,
}

struct Stapel {
    block: Arc<Block>,
    puffer: OnceLock<w::Buffer>,
}
struct Kamera {
    daten: w::Buffer,
    bindung: w::BindGroup,
}
struct Programme {
    layout: w::BindGroupLayout,
    mantel: w::Buffer,
    pass: [w::RenderPipeline; 4],
}
impl Programme {
    fn neu(d: &w::Device, format: w::TextureFormat) -> Self {
        let shader = d.create_shader_module(w::ShaderModuleDescriptor {
            label: Some("Stäbe"),
            source: w::ShaderSource::Wgsl(include_str!("staebe.wgsl").into()),
        });
        let layout = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
            label: Some("Stabkamera"),
            entries: &[w::BindGroupLayoutEntry {
                binding: 0,
                visibility: w::ShaderStages::VERTEX_FRAGMENT,
                ty: w::BindingType::Buffer {
                    ty: w::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pl = d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let attribute =
            w::vertex_attr_array![0=>Float32x3,1=>Float32,2=>Float32x3,3=>Uint32,4=>Uint32];
        let querschnitt = w::vertex_attr_array![5=>Float32x4];
        let layout_v = [
            w::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instanz>() as u64,
                step_mode: w::VertexStepMode::Instance,
                attributes: &attribute,
            },
            w::VertexBufferLayout {
                array_stride: 16,
                step_mode: w::VertexStepMode::Vertex,
                attributes: &querschnitt,
            },
        ];
        let pass = std::array::from_fn(|i| {
            let fern = i % 2 == 0;
            d.create_render_pipeline(&w::RenderPipelineDescriptor {
                label: Some("Instanzierte Rundstäbe"),
                layout: Some(&pl),
                vertex: w::VertexState {
                    module: &shader,
                    entry_point: Some(if fern { "achse" } else { "rund" }),
                    buffers: if fern { &layout_v[..1] } else { &layout_v },
                    compilation_options: Default::default(),
                },
                fragment: Some(w::FragmentState {
                    module: &shader,
                    entry_point: Some(if i >= 2 { "schneiden" } else { "malen" }),
                    targets: &[Some(w::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: w::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: w::PrimitiveState {
                    topology: if fern {
                        w::PrimitiveTopology::TriangleStrip
                    } else {
                        w::PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: Some(w::DepthStencilState {
                    format: w::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: w::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        });
        Self {
            layout,
            mantel: geometriepuffer(d, "Einheitszylinder", raster::mantel(), false),
            pass,
        }
    }
}
#[derive(Default)]
pub(super) struct Cache {
    stapel: HashMap<u32, Arc<Stapel>>,
    kamera: Arc<OnceLock<Kamera>>,
}
struct Auftrag {
    uniform: Uniform,
    mitte: Punkt,
    format: w::TextureFormat,
    kamera: Arc<OnceLock<Kamera>>,
    sichtbar: Vec<(Arc<Stapel>, bool, std::ops::Range<u32>)>,
}
impl Cache {
    pub(super) fn zeichnen(
        &mut self,
        maler: &egui::Painter,
        rect: egui::Rect,
        m: &Bestand,
        c: &Camera,
        size: [usize; 2],
        schnitt: Schnitt,
        wahl: Option<u32>,
        format: w::TextureFormat,
    ) -> usize {
        let mut uniform = Uniform::new(c, size, m.mass, format.is_srgb());
        uniform.keys = [wahl.unwrap_or(0), 0, 0, 0];
        if let Some((j, x, rev)) = schnitt.filter(|(j, x, _)| *j < 3 && x.is_finite()) {
            uniform.lo = [-f32::MAX, -f32::MAX, -f32::MAX, 1.];
            uniform.hi = [f32::MAX; 4];
            let grenze = (x - m.mitte[j]) as f32;
            if rev {
                uniform.lo[j] = grenze
            } else {
                uniform.hi[j] = grenze
            }
        }
        // Identität des unveränderlichen Blocks statt Vergleich aller Stäbe.
        // Ein entfernter oder ersetzter Block gibt seinen Puffer wieder frei.
        self.stapel
            .retain(|nr, s| m.bloecke.get(nr).is_some_and(|b| Arc::ptr_eq(&s.block, b)));
        let mut n = 0;
        let sichtbar = m
            .kandidaten(c, [0.; 2], size.map(|v| v as f32), schnitt)
            .map(|b| {
                let bereich = m.bereich(b);
                n += bereich.len();
                let s = self.stapel.entry(b.nummer).or_insert_with(|| {
                    Arc::new(Stapel {
                        block: b.clone(),
                        puffer: OnceLock::new(),
                    })
                });
                (
                    s.clone(),
                    b.fern(c),
                    bereich.start as u32..bereich.end as u32,
                )
            })
            .collect();
        maler.add(bridge::Callback::new_paint_callback(
            rect,
            Auftrag {
                uniform,
                mitte: m.mitte,
                format,
                kamera: self.kamera.clone(),
                sichtbar,
            },
        ));
        n
    }
}
impl bridge::CallbackTrait for Auftrag {
    fn prepare(
        &self,
        d: &w::Device,
        queue: &w::Queue,
        _: &bridge::ScreenDescriptor,
        _: &mut w::CommandEncoder,
        r: &mut bridge::CallbackResources,
    ) -> Vec<w::CommandBuffer> {
        if r.get::<Programme>().is_none() {
            r.insert(Programme::neu(d, self.format));
        }
        let p = r.get::<Programme>().unwrap();
        let k = self.kamera.get_or_init(|| {
            let daten = d.create_buffer(&w::BufferDescriptor {
                label: Some("Stabkamera"),
                size: std::mem::size_of::<Uniform>() as u64,
                usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bindung = d.create_bind_group(&w::BindGroupDescriptor {
                label: None,
                layout: &p.layout,
                entries: &[w::BindGroupEntry {
                    binding: 0,
                    resource: daten.as_entire_binding(),
                }],
            });
            Kamera { daten, bindung }
        });
        queue.write_buffer(&k.daten, 0, bytemuck::bytes_of(&self.uniform));
        for (s, _, _) in &self.sichtbar {
            s.puffer.get_or_init(|| {
                let lokal = |q| {
                    let V(x, y, z) = welt(q, self.mitte);
                    [x, y, z]
                };
                let daten = s
                    .block
                    .daten
                    .iter()
                    .map(|t| {
                        let [r, g, b] = t.farbe;
                        Instanz {
                            a: lokal(t.achse[0]),
                            b: lokal(t.achse[1]),
                            radius: t.radius,
                            id: t.id,
                            rgb: u32::from_le_bytes([r, g, b, 255]),
                        }
                    })
                    .collect::<Vec<_>>();
                geometriepuffer(d, "Stabblock", &daten, false)
            });
        }
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut w::RenderPass<'static>,
        r: &bridge::CallbackResources,
    ) {
        let p = r.get::<Programme>().unwrap();
        pass.set_bind_group(0, &self.kamera.get().unwrap().bindung, &[]);
        let mut aktiv = None;
        for (s, fern, bereich) in &self.sichtbar {
            if aktiv != Some(*fern) {
                let i = usize::from(!*fern) + 2 * usize::from(self.uniform.lo[3] > 0.);
                pass.set_pipeline(&p.pass[i]);
                if !fern {
                    pass.set_vertex_buffer(1, p.mantel.slice(..));
                }
                aktiv = Some(*fern);
            }
            pass.set_vertex_buffer(0, s.puffer.get().unwrap().slice(..));
            pass.draw(
                0..if *fern {
                    4
                } else {
                    raster::mantel().len() as u32
                },
                bereich.clone(),
            );
        }
    }
}
