import html,subprocess
C=subprocess.check_output(["git","-C","../proto","rev-parse","HEAD"],text=True).strip()
def link(f,n): return f"https://github.com/grodier/groundwork/blob/{C}/{f}#L{n}"
src=open("../proto/rust/src/window.rs").read().split("\n")
def line(s): return next(i+1 for i,l in enumerate(src) if s in l)
W="rust/src/window.rs"
CSS="""
:root{color-scheme:light dark;--bg:light-dark(#fbfbf2,#0d1c24);--sea:light-dark(#bfe3ee,#17323e);--ink:light-dark(#13242e,#e6f0ee);--soft:light-dark(#ecebdc,#152a34);--mag:light-dark(#c00f6b,#ff6bb5);--br:light-dark(#8f4414,#e0a072)}
:root[data-theme=light]{color-scheme:light}:root[data-theme=dark]{color-scheme:dark}
*{box-sizing:border-box;min-width:0}
body{margin:0;background:var(--bg);color:var(--ink);font:17px/1.55 Overpass,system-ui,sans-serif;overflow-x:clip}
.band{padding:clamp(28px,4vw,56px) max(5vw,16px)}.in{max-width:1080px;margin:auto}.sea{background:var(--sea)}
h1{font-size:clamp(34px,5vw,50px);line-height:1.05;margin:0 0 14px;font-weight:800;text-wrap:balance}h2{font-size:27px;line-height:1.15;margin:0 0 12px;font-weight:800;text-wrap:balance}
p{max-width:66ch;margin:0 0 14px}a{color:var(--mag);text-underline-offset:3px}.lead{font-size:20px}
.two{display:grid;grid-template-columns:minmax(0,430px) minmax(0,1fr);gap:clamp(24px,4vw,56px);align-items:start}
figure{margin:0}svg{width:100%;max-width:430px;height:auto;display:block}figcaption{font-size:15px;margin-top:8px}
ol.st{list-style:none;margin:0;padding:0;display:grid;gap:20px}ol.st b,.now b{font-size:19px;display:block;line-height:1.25}ol.st p,.now p{margin:4px 0 6px}
pre{margin:0;padding:10px 12px;background:var(--soft);overflow-x:auto;font:14px/1.5 ui-monospace,Menlo,monospace}
.src{font-size:14px}.tl{display:grid;gap:26px}.row{display:grid;grid-template-columns:92px minmax(0,1fr);gap:4px 10px;align-items:center;font-size:15px}
.t{display:flex;height:34px;gap:2px}.t i{font-style:normal;font-size:14px;display:grid;place-items:center;overflow:hidden;white-space:nowrap}.p{background:var(--ink);color:var(--bg)}.g{background:var(--mag);color:var(--bg)}
button{font:inherit;font-weight:700;min-height:44px;padding:8px 18px;border:2px solid var(--ink);background:var(--bg);color:var(--ink);cursor:pointer}button:disabled{opacity:.35;cursor:default}button:focus-visible,a:focus-visible,summary:focus-visible{outline:3px solid var(--mag);outline-offset:3px}
.ctl{display:flex;gap:10px;align-items:center;margin-bottom:18px}summary{cursor:pointer;font-weight:700;min-height:44px;padding:10px 0}
.meta{font-size:15px}.meta p{margin-bottom:6px}
@media(max-width:760px){.two{grid-template-columns:minmax(0,1fr)}}
"""
S=[("w","Wait for the last frame","The processor stops until the graphics chip says it has finished the frame before. That signal is called a fence.","device.wait_for_fences(&[self.frame_done], true, u64::MAX)?;","wait_for_fences"),
("a","Get an image to draw into","The window owns a few images and takes turns showing them. This asks which one is next.","self.loader.acquire_next_image(self.handle, …)","acquire_next_image("),
("r","Write the orders","Clear the sky, draw the ground, draw the two cubes. Nothing is drawn yet. The processor is only writing a list.","renderer.record(self.cmd, …, t);","renderer.record("),
("s","Hand them over","The list goes to the graphics chip and the processor carries on at once. It doesn't wait for the drawing.","device.queue_submit2(self.gpu.queue, &[submit], self.frame_done)?;","queue_submit2"),
("p","Ask to show it","The processor asks for the image to go on screen when it's ready. This request is made before the drawing is done.","self.loader.queue_present(self.gpu.queue, &present)","queue_present"),
("g","The graphics chip draws","It waits until the screen has let go of the image, then works through the list. When it finishes, it signals twice: once to the screen, once to the processor.",".semaphore(self.image_ready)",".semaphore(self.image_ready)"),
("d","The screen shows it","The image appears at the screen's next refresh. Meanwhile the processor's wait ends and the next frame begins.",".present_mode(vk::PresentModeKHR::FIFO)","PresentModeKHR::FIFO")]
def box(k,x,y,h,lines,cls="n"):
    fill={"n":"var(--bg)","g":"var(--mag)","q":"none"}[cls]; tc="var(--bg)" if cls=="g" else "currentColor"
    dash=' stroke-dasharray="4 3"' if cls=="q" else ""
    y0=y+h/2-(len(lines)-1)*7.5+4.5
    return f'<g data-s="{k}"><rect x="{x-51}" y="{y}" width="102" height="{h}" fill="{fill}" stroke="currentColor" stroke-width="1.5"{dash}/>'+"".join(f'<text x="{x}" y="{y0+i*15}" text-anchor="middle" fill="{tc}">{l}</text>' for i,l in enumerate(lines))+"</g>"
def arr(k,d,label=None,lx=0,ly=0,anchor="middle",dash=False):
    return f'<g data-s="{k}"><path d="{d}" fill="none" stroke="currentColor" stroke-width="1.5"{" stroke-dasharray=\"5 4\"" if dash else ""} marker-end="url(#a)"/>'+(f'<text x="{lx}" y="{ly}" text-anchor="{anchor}">{label}</text>' if label else "")+"</g>"
P,G,D=56,182,308
SVG=f'''<svg viewBox="0 0 364 492" role="img" aria-label="One frame passes from the processor to the graphics chip to the screen, with time running downwards" fill="currentColor" font-family="Overpass,system-ui,sans-serif" font-size="13">
<defs><marker id="a" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" orient="auto"><path d="M0 0L8 4L0 8z" fill="currentColor"/></marker></defs>
<g font-weight="800" font-size="14" text-anchor="middle"><text x="{P}" y="16">Processor</text><text x="{G}" y="16">Graphics chip</text><text x="{D}" y="16">Screen</text></g>
{box("w",P,30,44,["Wait for the","last frame"],"q")}{box("a",P,84,32,["Get an image"])}{box("r",P,126,50,["Write","the orders"])}{box("s",P,186,32,["Hand over"])}{box("p",P,228,32,["Ask to show"])}
{box("a",D,30,86,["Showing the","last frame"],"q")}{box("g",G,282,92,["Draws ground","then cubes"],"g")}{box("d",P,420,54,["Next frame","starts"],"q")}{box("d",D,420,54,["Shows the","new frame"])}
{arr("a",f"M{D-51} 100H{P+53}","next image",G,94)}{arr("s",f"M{P+51} 202H{G}V280","the list",G+6,218,"start")}{arr("p",f"M{P+51} 244H{D}V418","please show this",D-4,238,"end",True)}
{arr("g",f"M{G} 374V447H{P+53}","fence",G-32,440)}{arr("g",f"M{G} 374V447H{D-53}","finished",G+37,440)}
</svg>'''
def head(t,desc): return f'<!DOCTYPE html>\n<html lang="en"><head><meta charset="utf-8"><title>{t}</title><meta name="claude:search" content="{desc}"><meta name="viewport" content="width=device-width,initial-scale=1"><link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Overpass:wght@400;700;800&display=swap"><style>{CSS}</style></head><body>'
def codeb(s): return f'<pre>{html.escape(s[3])}</pre><a class="src" href="{link(W,line(s[4]))}">window.rs, line {line(s[4])}</a>'
REST=f'''<section class="band sea"><div class="in"><h2>Overlapping the work makes frames come faster</h2>
<p>The Rust test finishes one frame completely before starting the next. The C++ one starts the next while the last is still being drawn. Say the processor needs 3 ms and the graphics chip 5 ms:</p>
<div class="tl"><div><p><b>One at a time: a frame every 8 ms</b></p><div class="row"><span>Processor</span><div class="t"><i class="p" style="width:18.75%">3</i><i style="width:31.25%"></i><i class="p" style="width:18.75%">3</i></div><span>Graphics</span><div class="t"><i style="width:18.75%"></i><i class="g" style="width:31.25%">5</i><i style="width:18.75%"></i><i class="g" style="width:31.25%">5</i></div></div></div>
<div><p><b>Overlapped: a frame every 5 ms</b></p><div class="row"><span>Processor</span><div class="t"><i class="p" style="width:18.75%">3</i><i style="width:12.5%"></i><i class="p" style="width:18.75%">3</i><i style="width:12.5%"></i><i class="p" style="width:18.75%">3</i></div><span>Graphics</span><div class="t"><i style="width:18.75%"></i><i class="g" style="width:31.25%">5</i><i class="g" style="width:31.25%">5</i><i class="g" style="width:18.75%">…</i></div></div></div></div>
<p style="margin-top:18px">These times are made up to show the idea; we haven't measured yours. The price of overlapping is that what you see is slightly older, and each frame needs its own fence and list. Our engine will overlap, starting with <a href="https://github.com/grodier/groundwork/issues/9">the window slice</a>.</p></div></section>
<section class="band"><div class="in"><h2>Try it</h2><p>In a later scene the processor needs 6 ms and the graphics chip 9 ms. Ignoring the screen's refresh, how often does a frame finish one at a time, and how often when overlapped? Which side would you speed up first?</p>
<details><summary>Show the answer</summary><p>One at a time it's 6 + 9, so every 15 ms. Overlapped it's the slower of the two, every 9 ms. Speed up the graphics side first: while it takes 9 ms, a faster processor changes nothing.</p></details></div></section>
<section class="band sea meta"><div class="in"><p>Written 25 December 2026 about the Rust test program, version <a href="https://github.com/grodier/groundwork/commit/{C}">{C[:7]}</a>.</p><p>Covers window.rs and renderer.rs. This is a sample, so the engine itself will differ.</p><p>Official source: <a href="https://docs.vulkan.org/guide/latest/synchronization.html">Vulkan guide, synchronization</a>. <a href="index.html">All pages</a></p></div></section>'''
def lead(): return '<h1>How a frame gets drawn</h1><p class="lead">The processor writes a list of orders. The graphics chip carries them out a little later. Much of the code is there to stop either one getting ahead of the other.</p>'
cap='<figcaption>One frame, with time running down the page. Not to scale.</figcaption>'
steps="".join(f"<li><b>{s[1]}</b><p>{s[2]}</p>{codeb(s)}</li>" for s in S)
A=head("How a frame gets drawn","An explainer on how one frame passes from the processor to the graphics chip to the screen. A diagram sits beside seven written steps, with a timing comparison and one question to try.")+f'<header class="band sea"><div class="in two"><div>{lead()}<p>Read the diagram from the top. The seven steps are explained underneath.</p></div><figure>{SVG}{cap}</figure></div></header><section class="band"><div class="in"><h2>The seven steps</h2><ol class="st">{steps}</ol></div></section>{REST}</body></html>'
slides="".join(f'<div class="now" data-n="{i}"{"" if i==0 else " hidden"}><b>{s[1]}</b><p>{s[2]}</p>{codeb(s)}</div>' for i,s in enumerate(S))
B=head("How a frame gets drawn, step by step","An interactive explainer on how one frame passes from the processor to the graphics chip to the screen. Next and Back light up one part of the diagram at a time, with a timing comparison and one question to try.")+f'<header class="band sea"><div class="in">{lead()}<div class="two"><figure>{SVG}{cap}</figure><div><div class="ctl"><button id="back">Back</button><button id="next">Next</button><span id="pos" aria-live="polite"></span></div>{slides}</div></div></div></header>{REST}'+'''<script>{const K="warspgd".split(""),q=s=>[...document.querySelectorAll(s)];let n=0;const go=d=>{n=Math.max(0,Math.min(6,n+d));q("[data-s]").forEach(e=>e.style.opacity=e.dataset.s===K[n]?1:.22);q(".now").forEach(e=>e.hidden=+e.dataset.n!==n);pos.textContent=`Step ${n+1} of 7`;back.disabled=n===0;next.disabled=n===6};const back=document.getElementById("back"),next=document.getElementById("next"),pos=document.getElementById("pos");back.onclick=()=>go(-1);next.onclick=()=>go(1);go(0)}</script></body></html>'''
I=head("How groundwork works","The contents page of a small library explaining how the groundwork engine works. It lists each explainer page with the question it answers and when it was written.")+'''<header class="band sea"><div class="in"><h1>How groundwork works</h1><p class="lead">Pages made to answer one question each. This is a sample with one question answered in two styles, so you can pick.</p></div></header><section class="band"><div class="in"><ol class="st"><li><b><a href="frame-picture.html">How does a frame get drawn? One picture</a></b><p>The whole diagram, then every step written out. Everything is visible at once.</p></li><li><b><a href="frame-steps.html">How does a frame get drawn? Step by step</a></b><p>Tap through and the diagram lights up one part at a time.</p></li></ol></div></section></body></html>'''
import os; os.makedirs("site",exist_ok=True)
for f,t in [("index.html",I),("frame-picture.html",A),("frame-steps.html",B)]: open("site/"+f,"w").write(t)
