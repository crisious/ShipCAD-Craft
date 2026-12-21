"""Render the two viewport materials using the installed ComfyUI nodes.
Run with ComfyUI's Python interpreter and its root on PYTHONPATH.
The Rust app embeds the outputs, and never starts a server.
"""
from pathlib import Path
import comfy.cli_args
comfy.cli_args.args.cpu = True
import torch
from PIL import Image
from comfy_extras.nodes_post_processing import Blur, Blend
from nodes import EmptyImage, ImageScale

torch.set_num_threads(2)
x = torch.linspace(-1, 1, 400)[None, :]
y = torch.linspace(-1, 1, 250)[:, None]
def layer(rgb):
    return EmptyImage().generate(400, 250, 1, rgb)[0]
def render(name, base, tint, contrast):
    # Diffuse skylight and a second, lower reflection. All RGB layers are
    # composed in ComfyUI before upscaling and adding the drafting grid.
    sky = torch.exp(-1.2*x*x - 1.45*(y+0.22)**2)
    reflected = torch.exp(-1.4*(x-0.1)**2 - 12*(y-0.25)**2)
    light = layer(tint) * (sky + 0.19 * reflected)[None, :, :, None]
    light = Blur.execute(light, 12, 6.0)[0]
    color = Blend.execute(layer(base), light, 0.83, 'screen')[0]
    field = ImageScale().upscale(color,'bicubic',1600,1000,'disabled')[0]
    u = (torch.arange(1600)[None,:]-800).remainder(40)
    v = (torch.arange(1000)[:,None]-500).remainder(40)
    grid = ((u==0)|(v==0)).float() * 0.20 + ((u<3)&(v<3)).float() * 0.8
    dots = grid[None,:,:,None].expand(-1,-1,-1,3)
    if name == 'paper':
        result = Blend.execute(field,1-dots,contrast,'multiply')[0]
    else:
        result = Blend.execute(field,dots,contrast,'screen')[0]
    Image.fromarray((result[0]*255).round().byte().numpy()).save(Path(__file__).with_name(name+'.png'))
render('ocean',0x0B192A,0x20496A,0.116)
render('paper',0xDEE6F0,0xFCFFFF,0.134)
