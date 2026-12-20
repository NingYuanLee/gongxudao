//! Local SVG nodes for the shared motion tracks. No HTML parsing, browser, file or network APIs.
(() => {
'use strict';
globalThis.window=globalThis;
const selectors=new Map();
function match(q){
  if(selectors.has(q))return selectors.get(q);
  const neg=q.match(/:not\((\[[^\]]+\])\)$/);
  if(neg){
    const a=match(q.slice(0,-neg[0].length)),b=match(neg[1]);
    return n=>a(n)&&!b(n);
  }
  const m=q.match(/^(\w+)?(?:\[([-\w]+)(?:(\^?=)"([^"]*)")?\])?$/);
  if(!m)throw Error('Unsupported motion selector '+q);
  const [,tag,key,op,val]=m;
  const f=n=>(!tag||n.tag===tag)&&(!key||(op==='^='?n.attrs[key]?.startsWith(val):
    op==='='?n.attrs[key]===val:key in n.attrs));
  selectors.set(q,f);
  return f;
}
class Matrix {
  constructor(v=[1,0,0,1,0,0]){
    this.values=v;
    [this.a,this.b,this.c,this.d,this.e,this.f]=v;
  }
  inverse(){
    const {a,b,c,d,e,f}=this,k=a*d-b*c;
    return new Matrix([d/k,-b/k,-c/k,a/k,(c*f-d*e)/k,(b*e-a*f)/k]);
  }
  multiply(other){return new Matrix(XzMotion.mul(this.values,other.values))}
  toString(){return XzMotion.matrix(this.values)}
}
globalThis.DOMMatrix=Matrix;
function transform(expr){
  const items=[];
  for(const [,name,args] of (expr||'').matchAll(/([a-zA-Z]+)\(([^)]*)\)/g)){
    const v=args.trim().split(/[\s,]+/).map(Number),[a,b=0,c=0]=v;
    let m;
    switch(name){
      case 'matrix':m=v;break;
      case 'translate':m=[1,0,0,1,a,b];break;
      case 'scale':m=[a,0,0,v.length>1?b:a,0,0];break;
      case 'rotate':m=XzMotion.pivot(b,c,a);break;
      case 'skewX':m=[1,0,Math.tan(a*Math.PI/180),1,0,0];break;
      default:throw Error('Unsupported transform '+name);
    }
    items.push({matrix:new Matrix(m)});
  }
  return {baseVal:{numberOfItems:items.length,getItem:i=>items[i],
    consolidate:()=>items.length?items.reduce((a,b)=>({matrix:a.matrix.multiply(b.matrix)})):null}};
}
const meta=/^data-|^aria-|^style$|^role$|^font-|^text-anchor$/;
// The embedded scripts have a fixed set of attribute names. Classify each only once.
const isMeta=Object.create(null);
class Node {
  constructor(tag,attrs={}){
    this.tag=tag;
    this.attrs=attrs;
    this.children=[];
    this.style={};
    if(attrs.style==='display:none')this.style.display='none';
    this.parentNode=null;
  }
  get transform(){return this._matrix||=transform(this.attrs.transform)}
  get parentElement(){return this.parentNode}
  get firstElementChild(){return this.children[0]||null}
  get lastElementChild(){return this.children.at(-1)||null}
  get nextElementSibling(){
    const list=this.parentNode?.children;
    return list?.[list.indexOf(this)+1]||null;
  }
  get dataset(){
    const d={};
    for(const k in this.attrs)if(k.startsWith('data-'))d[k.slice(5)]=this.attrs[k];
    return d;
  }
  hasAttribute(k){return k in this.attrs}
  getAttribute(k){return this.attrs[k]??null}
  setAttribute(k,v){
    this.attrs[k]=String(v);
    this.markup=null;
    if(k==='transform')this._matrix=null;
  }
  removeAttribute(k){
    delete this.attrs[k];this.markup=null;
    if(k==='transform')this._matrix=null;
  }
  remove(){
    const p=this.parentNode;
    if(!p)return;
    p.children.splice(p.children.indexOf(this),1);
    this.parentNode=null;
  }
  append(...nodes){
    for(const n of nodes){
      n.remove();this.children.push(n);n.parentNode=this;
    }
  }
  prepend(...nodes){
    for(const n of nodes){n.remove();n.parentNode=this}
    this.children.unshift(...nodes);
  }
  before(n){this.place(n,0)}
  after(n){this.place(n,1)}
  place(n,offset){
    const parent=this.parentNode;
    if(!parent||this===n)return;
    n.remove();n.parentNode=parent;
    const list=parent.children;
    list.splice(list.indexOf(this)+offset,0,n);
  }
  replaceWith(n){this.before(n);this.remove()}
  replaceChildren(...nodes){
    for(const n of this.children)n.parentNode=null;
    this.children=[];this.append(...nodes);
  }
  cloneNode(deep=false){
    const clone=new Node(this.tag,{...this.attrs});
    clone.style={...this.style};
    if(deep)for(const n of this.children)clone.append(n.cloneNode(true));
    return clone;
  }
  closest(q){
    const f=match(q);
    for(let n=this;n;n=n.parentNode)if(f(n))return n;
    return null;
  }
  querySelector(q){return this.querySelectorAll(q,true)[0]||null}
  querySelectorAll(q,first=false){
    const direct=q.startsWith(':scope > ');
    if(direct)q=q.slice(9);
    const path=q.split(' '),test=match(path.pop()),parent=path[0],found=[];
    function visit(node){
      for(const n of node.children){
        if(test(n)&&(!parent||node.closest(parent))){
          found.push(n);if(first)return true;
        }
        if(!direct&&n.children.length&&visit(n))return true;
      }
    }
    visit(this);return found;
  }
  // A finished clip owns its clones. Break their backlinks before building
  // the next tree so reference counting can reclaim them without a full GC.
  detach(){
    this.parentNode=null;
    for(let i=0;i<this.children.length;i++)this.children[i].detach();
  }
  // Emit only paint attributes. The driver and all input strings are embedded in the executable.
  xml(){
    if(this.style.display==='none'||this.attrs.visibility==='hidden'||this.attrs.opacity==='0')return '';
    if(!this.markup){
      let out='<'+this.tag;
      for(const k in this.attrs){
        if(isMeta[k]??=meta.test(k))continue;
        const v=this.attrs[k];
        out+=' '+k+'="'+v+'"';
      }
      this.markup=out;
    }
    let s=this.markup;
    if(this.style.opacity!=null)s+=' alpha="'+this.style.opacity+'"';
    if(!this.children.length)return s+'/>';
    s+='>';
    for(let i=0;i<this.children.length;i++)s+=this.children[i].xml();
    return s+'</'+this.tag+'>';
  }
}
// The coat splits the nodes before the ivory marking away from the ones above it.
// A partial ancestor is copied with all its transforms and clips, as in Range.extractContents.
function range(){
  let root,stop;
  return {
    setStart(n,i){if(i!==0)throw Error('unexpected range start');root=n},
    setEndBefore(n){stop=n},
    extractContents(){
      let branch=stop,out=null;
      while(branch!==root){
        const parent=branch.parentNode,clone=parent===root?new Node('g'):parent.cloneNode();
        for(const prev of parent.children.slice(0,parent.children.indexOf(branch)))clone.append(prev);
        if(out)clone.append(out);
        branch=parent;out=clone;
      }
      return out;
    }
  };
}
globalThis.document={createElementNS:(_,tag)=>new Node(tag),createRange:range};
function inflate([tag,attrs,children]){
  const n=new Node(tag,attrs);
  for(const child of children)n.append(inflate(child));
  return n;
}
// In the desktop process a session can cover many more combinations than a review page.
class Recent extends Map{
  constructor(limit){super();this.limit=limit;}
  get(key){
    const value=super.get(key);
    if(value!==undefined){this.delete(key);super.set(key,value)}
    return value;
  }
  set(key,value){
    if(this.size>=this.limit&&!this.has(key))this.delete(this.keys().next().value);
    return super.set(key,value);
  }
}
// The native painter resolves static <use> references without a JS tree.
// Only a moving detail needs the source nodes to clone or measure.
const sources=new Recent(48);
function source(){
  if(!sources.has(this)){
    const holder=new Node('g');
    holder.append(inflate(JSON.parse(this.tree)));
    sources.set(this,holder);
    return holder;
  }
  return sources.get(this);
}
// Ear linings copy a part's properties and replace its points. Keep samples off the part itself.
const contours=new WeakMap();
globalThis.XzEmbedded={
  bend:nativeBend,
  cache:limit=>new Recent(limit),
  place(id,key,art,m){
    const data=nativePlace(art.ring,m),n=data.length-4;
    const l=data[n],t=data[n+1],r=data[n+2],b=data[n+3];
    return {id,key,art,m,pts:data.subarray(0,n),l,t,r,b,
      w:Math.max(.1,r-l),h:Math.max(.1,b-t),x:(l+r)/2,y:(t+b)/2};
  },
  outside:(points,m,box)=>nativeOutside(points,m,box),
  contour(p){
    if(contours.has(p))return contours.get(p);
    const packed=ArrayBuffer.isView(p.pts);
    const data=new Float64Array(packed?p.pts:p.pts.length*4);
    if(packed){
      for(let i=0;i<data.length;i+=4){
        data[i]=(data[i]-p.x)/p.w;
        data[i+1]=(data[i+1]-p.y)/p.h;
      }
    }else{
      let i=0;
      for(const [x,y,w,offset] of p.pts){
        data[i++]=(x-p.x)/p.w;data[i++]=(y-p.y)/p.h;
        data[i++]=w;data[i++]=offset||0;
      }
    }
    contours.set(p,data);
    return data;
  },
  pairs(links,a,b,key,reverse){
    if(!links.has(key)){
      const tip=a.key.startsWith('ear')||a.key==='tuft';
      const data=nativeLinks(this.contour(a),this.contour(b),tip);
      links.set(key,data.subarray(0,data.length/2));
      if(key!==reverse)links.set(reverse,data.subarray(data.length/2));
    }
    return links.get(key);
  },
  mark(a,b,t,r){
    const data=p=>p.numeric||=new Float64Array(p.flat());
    return nativeMark(data(a),data(b),[t,r.x,r.y,r.w,r.h]);
  },
  ink(shape,t,r,a,b){
    const packed=shape.pairs;
    const paths=nativeInk(packed,[t,r.x,r.y,r.w,r.h,r.plant??-1,a.x,a.y,a.w,a.h,b.x,b.y,b.w,b.h]);
    shape.rim.setAttribute('d',paths[0]);
    if(shape.innerRim)shape.innerRim.setAttribute('d',paths[1]);
    shape.stroke.setAttribute('d',paths[2]);
    if(shape.key==='head'){
      for(let i=0;i<shape.points.length;i++){
        const k=i*8,p=shape.points[i];
        p[0]=r.x+r.w*(packed[k]+(packed[k+4]-packed[k])*t);
        p[1]=r.y+r.h*(packed[k+1]+(packed[k+5]-packed[k+1])*t);
      }
    }
  },
  init(json){
    this.rig=JSON.parse(json);
    for(const art of this.rig.art){
      Object.defineProperty(art,'el',{get:source});
      art.svg=art.ring?'data-boundary':'';
      if(art.ring)art.ring=new Float64Array(art.ring);
    }
  }
};
})();
