//! Draws Bà Nà Hills: the clouds in a picture of half the size, then the whole view over them,
//! enlarged on very fine screens.

use crate::renderer::{
    Layer, Program, buffer, plain_target, required, sampler, upload, viewport, write,
};
use puwdesk::{
    theme_pack::Pack,
    themes::ba_na_hills::{Scene, TEXTURES, Uniform, drawn_size},
};
use std::mem::size_of;
use windows::{
    Win32::{
        Foundation::E_INVALIDARG,
        Graphics::{Direct3D::*, Direct3D11::*, Dxgi::*},
    },
    core::{Error, Result},
};

/// What the theme needs once per graphics device.
pub struct BridgeGpu {
    clouds: Program,
    view: Program,
    copy: Program,
    textures: Vec<Option<ID3D11ShaderResourceView>>,
    samplers: [Option<ID3D11SamplerState>; 2],
    uniform: ID3D11Buffer,
}
/// What it needs for each screen; released before the swapchain changes size.
pub struct BridgeTarget {
    screen: Option<ID3D11RenderTargetView>,
    clouds: Layer,
    /// The view before it is enlarged; none where it is drawn on the screen itself.
    view: Option<Layer>,
}

impl BridgeGpu {
    pub fn create(device: &ID3D11Device, pack: &Pack) -> Result<Self> {
        let texture = |name: &&str| {
            let texture = pack.texture(name).ok_or_else(|| {
                Error::new(E_INVALIDARG, format!("Theme pack has no texture {name}"))
            })?;
            upload(device, texture).map(Some)
        };
        Ok(Self {
            clouds: Program::new(device, pack, "vs_full", "fs_cloud")?,
            view: Program::new(device, pack, "vs_full", "fs_scene")?,
            copy: Program::new(device, pack, "vs_full", "fs_copy")?,
            textures: TEXTURES.iter().map(texture).collect::<Result<_>>()?,
            samplers: [
                Some(sampler(device, D3D11_TEXTURE_ADDRESS_CLAMP)?),
                Some(sampler(device, D3D11_TEXTURE_ADDRESS_WRAP)?),
            ],
            uniform: buffer(device, size_of::<Uniform>(), D3D11_BIND_CONSTANT_BUFFER)?,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        swapchain: &IDXGISwapChain1,
        raster: &ID3D11RasterizerState,
        target: &mut Option<BridgeTarget>,
        size: [u32; 2],
        scene: &Scene,
    ) -> Result<()> {
        let drawn = drawn_size(size);
        if target.is_none() {
            let view = (drawn != size).then(|| Layer::new(device, drawn));
            *target = Some(BridgeTarget {
                screen: Some(plain_target(device, swapchain)?),
                clouds: Layer::new(device, drawn.map(|side| side.div_ceil(2)))?,
                view: view.transpose()?,
            });
        }
        let target = required(target.as_ref(), "screen")?;
        write(
            ctx,
            &self.uniform,
            bytemuck::bytes_of(&scene.uniform(drawn)),
        )?;
        let earlier = TEXTURES.len() as u32;
        unsafe {
            ctx.RSSetState(raster);
            ctx.IASetInputLayout(None);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.uniform.clone())]));
            ctx.PSSetShaderResources(0, Some(&self.textures));
            ctx.PSSetSamplers(0, Some(&self.samplers));
            ctx.OMSetBlendState(None, None, u32::MAX);
            // A picture must not be bound as a texture while it is drawn into.
            let pass = |program: &Program, from: &Option<_>, to: &Option<_>, size| {
                ctx.PSSetShaderResources(earlier, Some(&[None]));
                ctx.OMSetRenderTargets(Some(std::slice::from_ref(to)), None);
                ctx.PSSetShaderResources(earlier, Some(std::slice::from_ref(from)));
                viewport(ctx, size);
                program.set(ctx);
                ctx.Draw(3, 0);
            };
            let clouds = &target.clouds;
            pass(&self.clouds, &None, &clouds.target, clouds.size);
            if let Some(view) = &target.view {
                pass(&self.view, &clouds.view, &view.target, drawn);
                pass(&self.copy, &view.view, &target.screen, size);
            } else {
                pass(&self.view, &clouds.view, &target.screen, size);
            }
            ctx.OMSetRenderTargets(None, None);
        }
        Ok(())
    }
}
