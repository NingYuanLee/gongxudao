//! 本地 SVG 动画台。以屏幕坐标装配分层原画，原图坐标与前后遮挡保留在各自部件内。
(() => {
'use strict';
const ns = 'http://www.w3.org/2000/svg';
const set = (e, k, v) => {
  const s = String(v);
  if (e.getAttribute(k) !== s) e.setAttribute(k, s);
};
function svg(tag, attrs = {}, parent) {
  const e = document.createElementNS(ns, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  if (parent) parent.append(e);
  return e;
}
const round = x => Math.round(x * 100) / 100;
const clamp = t => Math.min(1, Math.max(0, t));
const mix = (a, b, t) => a + (b - a) * t;
const smooth = t => t*t*(3 - 2*t);
const ease = (t, start = 0, end = 1) => smooth(clamp((t - start) / (end - start)));
const arc = (t, start = 0, end = 1) => {
  const u = clamp((t - start) / (end - start));
  return 16 * u*u * (1-u)*(1-u);
};
const I = [1, 0, 0, 1, 0, 0];
const matrix = m => 'matrix(' + m.join(' ') + ')';
const point = ([a,b,c,d,e,f], x, y) => [a*x+c*y+e, b*x+d*y+f];
const det = m => m[0]*m[3] - m[1]*m[2];
const mul = ([a,b,c,d,e,f], [g,h,i,j,k,l]) =>
  [a*g+c*h, b*g+d*h, a*i+c*j, b*i+d*j, a*k+c*l+e, b*k+d*l+f];
const move = (x, y) => [1,0,0,1,x,y];
function pivot(x, y, angle, sx = 1, sy = sx, dx = 0, dy = 0) {
  const r = angle * Math.PI / 180, s = Math.sin(r), c = Math.cos(r);
  return [c*sx, s*sx, -s*sy, c*sy, x+dx-c*sx*x+s*sy*y, y+dy-s*sx*x-c*sy*y];
}
function bounds(arr) {
  let l = Infinity, t = Infinity, r = -Infinity, b = -Infinity;
  for (const [x,y] of arr) {
    l = Math.min(l,x); r = Math.max(r,x); t = Math.min(t,y); b = Math.max(b,y);
  }
  return {l,t,r,b,w:Math.max(.1,r-l),h:Math.max(.1,b-t),x:(l+r)/2,y:(t+b)/2};
}

// 桌宠内嵌的是同一套局部坐标与笔触。网页仍按需加载原始 SVG。
let data=window.XzEmbedded?.rig, bank, parsed, pending, serial = 0, original=null;
// 仅在同步装配导出稿时使用原始笔触。预览的水彩缓存和当前播放位置保持不变。
function withOriginalArt(build){
  const previous=original;
  original=new Map();
  try{return build()}finally{original=previous}
}
// 领巾、铃铛和眼睛的补间需要直接复制部件中的小组。
// 导出时从源笔触取样，缓存只活到这次同步装配结束。
function artSource(p){
  if(!original)return p.art.el;
  if(!original.has(p.art)){
    const g=svg('g');
    g.innerHTML=p.art.svg;
    original.set(p.art,g);
  }
  return original.get(p.art);
}
const newId = () => 'xzm-' + (++serial);
async function load() {
  if (!window.motionLayers) await new Promise((ok, fail) => {
    const script = document.createElement('script');
    script.src = '../../derived/character/motion-data.js';
    script.onload = ok;
    script.onerror = () => fail(new Error('未找到本地动画图层 motion-data.js'));
    document.head.append(script);
  });
  // 本地普通脚本无需联网，也不依赖文件协议下受限的跨文件 DOM 读取。
  const bytes = Uint8Array.from(atob(window.motionLayers), ch => ch.charCodeAt(0));
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'));
  data = await new Response(stream).json();
  delete window.motionLayers;
  const cache = svg('svg', {width:0, height:0, style:'position:absolute;overflow:hidden', 'aria-hidden':true}, document.body);
  bank = svg('defs', {}, cache);
  bank.innerHTML = data.defs;
}
// 分层查看、道具与导出直接用原始矢量，只有播放器需要预解码水彩。
function originalsReady(){ return parsed ||= load(); }
function ready(){ return pending ||= originalsReady().then(loadBrushes); }
function sceneParts(){
  // 只从道具索引取情景分件。先集中挂载，再读取每件的边界。
  const keys=Object.keys(data.props).filter(k=>k.startsWith('scene-'));
  for(const key of keys)mount(data.props[key]);
  return keys.map(key=>prop(key));
}

// 每个部件只解析一次。静止时按需引用，活动细节单独克隆，避免互相污染。
function mount(i) {
  const art = data.art[i];
  if (!art.el) {
    const el = svg('g', {id:'xza-'+i}, bank);
    el.innerHTML = art.svg;
    art.el = el;
  }
  return art;
}
function symbol(i) {
  // 桌宠已经带有边界数据。读取姿态坐标不必同时解析部件的完整图层。
  if(window.XzEmbedded)return data.art[i];
  const art=mount(i);
  if (!art.ring&&!art.rect) {
    const {x,y,width:w,height:h}=art.el.getBBox();
    art.rect = [[x,y],[x+w,y],[x+w,y+h],[x,y+h]];
  }
  return art;
}
// 水彩层单独作为矢量图复用。重复的毛流笔触不会在每个 <use> 中展开成几千个 DOM 节点。
// 不改任何路径、透明度和渐变，不生成或读取位图。所有关节与活动遮罩仍在主 SVG 中。
function copyDefinitions(target,source,known=new Set()){
  for(const [,id] of source.matchAll(/url\(#([-\w:.]+)\)/g)){
    if(known.has(id))continue;
    const def=document.getElementById(id);
    if(!def)throw Error('缺少定义 '+id);
    known.add(id);
    copyDefinitions(target,def.outerHTML,known);
    target.append(def.cloneNode(true));
  }
}
async function loadBrushes(){
  const layers=[];
  // 先集中挂载，再读取边界。避免每插入一组笔触就让浏览器重新排版。
  data.art.forEach((_,i)=>mount(i));
  for(let i=0;i<data.art.length;i++){
    const art=symbol(i);
    const washes=[];
    for(const group of art.el.querySelectorAll('g')){
      if(group.children.length<40||group.querySelector('[data-detail],[data-base],[data-ink]'))continue;
      // 伏地、仰望等原画把乳白额纹或尾尖夹在两排水彩笔触中。单独留出色面，
      // 只缓存其前后的散笔，让动画与导出都能沿同一条边界修改花纹。
      const children=[...group.children];
      // 10–16 的面罩还包着局部抬升变换，保留这层坐标。
      const pigment='path[fill^="url("]';
      const mark=el=>el.matches(pigment)||el.querySelector(pigment);
      if(!children.some(mark)){washes.push(group);continue}
      let run;
      for(const child of children){
        if(mark(child)){run=null;continue}
        if(!run){
          run=svg('g');
          child.before(run);
          washes.push(run);
        }
        run.append(child);
      }
    }
    for(const group of washes){
      if(group.children.length<40)continue;
      const {x,y,width,height}=group.getBBox();
      if(!width||!height)continue;
      const l=Math.floor(x)-2,t=Math.floor(y)-2,w=Math.ceil(width)+4,h=Math.ceil(height)+4;
      const src=group.innerHTML,holder=svg('defs');
      copyDefinitions(holder,src);
      const defs=holder.innerHTML;
      const xml='<svg xmlns="'+ns+'" viewBox="'+[l,t,w,h].join(' ')+'" width="'+w+'" height="'+h+'">'+
        '<defs>'+defs+'</defs><g>'+src+'</g></svg>';
      const href=URL.createObjectURL(new Blob([xml],{type:'image/svg+xml'}));
      const image=svg('image',{x:l,y:t,width:w,height:h,href});
      layers.push({group,image});
    }
  }
  await Promise.all(layers.map(async({group,image})=>{
    try{
      await image.decode();
      group.replaceChildren(image);
    }catch{
      // 浏览器不支持预解码时，直接保留原始笔触。
      URL.revokeObjectURL(image.getAttribute('href'));
    }
  }));
}
const models = window.XzEmbedded?.cache(5)||new Map();
// 桌宠按连续的四元组存轮廓。只在需要拆点的轨道中展开，浏览器沿用原始点列。
function points({pts}){
  if(!ArrayBuffer.isView(pts))return pts;
  const rows=[];
  for(let i=0;i<pts.length;i+=4)rows.push([pts[i],pts[i+1],pts[i+2],pts[i+3]]);
  return rows;
}
function describe(key, record) {
  const [id,...m] = record;
  const art = symbol(id);
  if(art.ring&&window.XzEmbedded)return window.XzEmbedded.place(id,key,art,m);
  const pts = [];
  if (art.ring) {
    const w = Math.sqrt(Math.abs(det(m)));
    const [a,b,c,d,e,f]=m;
    for (let i = 0; i < art.ring.length; i += 3) {
      const u=art.ring[i],v=art.ring[i+1];
      pts.push([a*u+c*v+e,b*u+d*v+f,w*art.ring[i+2],w*(art.inset?.[i/3]||0)]);
    }
  }
  const box = bounds(pts.length ? pts : art.rect.map(([x,y]) => point(m,x,y)));
  return {id, key, art, m, pts, ...box};
}
// 转身只需定位点。展开当前分件即可，避免为量脚距加载七套完整姿态。
function anchor(id,key) {
  return (models.get(id)?.[key]||describe(key,data.poses[id][key])).x;
}
function baseModel(id) {
  if (!models.has(id)) {
    const entries = Object.entries(data.poses[id]).map(([k,v]) => [k, describe(k,v)]);
    models.set(id, Object.fromEntries(entries));
  }
  return models.get(id);
}
// 换表情只在一次同步装配、求帧内生效，懒装的转身分段也使用同一套五官。
let expression=-1;
function model(id) {
  const base=baseModel(id);
  return expression<0?base:window.XzMotion.projectFace(base,expression);
}
function changeFace(n,build){
  const apply=fn=>{
    const prev=expression;
    expression=n;
    try{return fn()}finally{expression=prev}
  };
  const clip=apply(build);
  set(clip.el,'data-expression',n);
  return {...clip,render:(...args)=>apply(()=>clip.render(...args))};
}
// 组合画面使用统一的部件名，单独取道具时无需遍历身体原画。
function prop(name, m=I) {
  const id=data.props[name]??data.bodyParts[name];
  return describe(name, [id, ...m]);
}
class Piece {
  constructor(parent, spec) {
    this.p = spec;
    this.el = svg('g', {'data-part':spec.key, transform:matrix(spec.m)}, parent);
    if(spec.key==='headRim'){
      crownStroke(this.el,spec.art.crown);
      return;
    }
    if(original){
      // 仅在原画装配时记录来源，方便校对跨模式复用。导出 SVG 不带打包序号。
      this.el.sourceArt=spec.id;
      this.el.innerHTML=spec.art.svg;
      this.copy=this.el.firstElementChild;
    }else svg('use', {href:'#xza-'+spec.id}, this.el);
  }
  inline() {
    if (!this.copy) {
      this.copy = this.p.art.el.firstElementChild.cloneNode(true);
      this.el.replaceChildren(this.copy);
    }
    return this.copy;
  }
  // 内部图层原有的旋转、镜像和裁剪保留在子级。
  details(name) {
    if (!this.groups) this.groups = new Map();
    if (!this.groups.has(name)) {
      const q = '[data-detail="'+name+'"]';
      const groups = [...this.inline().querySelectorAll(q)].filter(n => !n.parentElement.closest(q)).map(n => {
        const g = svg('g', {'data-track':name});
        n.replaceWith(g);
        g.append(n);
        return g;
      });
      this.groups.set(name, groups);
    }
    return this.groups.get(name);
  }
  detail(name, tf) {
    for (const e of this.details(name)) set(e, 'transform', tf);
  }
  pose(m = I, opacity = 1) {
    set(this.el, 'transform', matrix(m === I ? this.p.m : mul(m,this.p.m)));
    if (opacity !== 1 || this.el.hasAttribute('opacity')) set(this.el, 'opacity', clamp(opacity));
  }
  turn(degrees, u=.5, v=.5, dx=0, dy=0, sx=1, sy=1) {
    const p = this.p;
    this.pose(pivot(p.l+u*p.w, p.t+v*p.h, degrees, sx, sy, dx, dy));
  }
}
// 露在耳朵外的颅顶剪影始终在耳朵后面。头部前层只保留真正的遮挡笔触。
function crownStroke(parent,d){
  return svg('path',{d,fill:'none',stroke:'#0b3535','stroke-width':8.3,'stroke-linecap':'round','stroke-linejoin':'round'},parent);
}
class Actor {
  constructor(id) {
    this.id = id;
    this.el = svg('g', {'data-actor':id});
    this.parts = {};
    const view=model(id);
    for (const [key,spec] of Object.entries(view)){
      if(key.startsWith('ear')&&!this.parts.headRim&&view.head.art.crown)
        this.parts.headRim=new Piece(this.el,{...view.head,key:'headRim'});
      this.parts[key]=new Piece(this.el,spec);
    }
  }
}
function stage(label, viewBox = '0 0 600 600') {
  return svg('svg', {viewBox, role:'img', 'aria-label':label, 'stroke-linecap':'round', 'stroke-linejoin':'round'});
}
window.XzMotion = {ready, originalsReady, cujuScore:()=>data.cujuScore, cujuArt:key=>data['cuju'+key], sceneParts, model, baseModel, anchor, crownStroke, changeFace, prop, describe, Piece, Actor, stage, newId, withOriginalArt, artSource, copyDefinitions,
  svg, set, round, clamp, mix, smooth, ease, arc, I, matrix, point, points, det, mul, move, pivot, bounds};
})();
