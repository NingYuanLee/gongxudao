//! 半背与全背的近颊遮挡。全侧及正面沿用跟随转身的同一套毛色与五官插值。
(() => {
'use strict';
const X=window.XzMotion;
const {pivot,mix,ease,visible,Piece}=X;
const faceKey=/^(eye|spot|nose|mouth|tear|accent)/;
// 全侧的眼鼻绕向外轮廓，半背的外翻颊毛在它们前面展开。保留原画中的耳后呆毛裁切。
function farFace(view,a,b){
  const near=a.nose&&a.eyeL?['eyeL','spotL','nose','mouth','tearL'].filter(key=>a[key]).map(key=>new Piece(view.el,a[key])):[];
  const cheek=new Piece(view.el,(a.cheek||b.cheek));
  // 转身轮廓已含颊毛外沿。只让腮红和鼻尖露出，不能在颅顶外再叠一遍颊边墨线。
  cheek.inline().lastElementChild.remove();
  return t=>{
    const head=view.tracks.head.pose;
    for(const part of near){
      const p=part.p,q=ease(t,0,p.key==='nose'?.687:.535);
      const w=1-q;
      visible(part.el,w>.02);
      if(w<=.02)continue;
      const edge=head.x+head.w*.478;
      const dx=Math.min(edge-w*p.w*.52,mix(p.x,edge,q))-p.x;
      part.pose(pivot(p.x,p.y,0,w,1-.2*q,dx,3*q));
    }
    const u=a.cheek?1-t:t;
    const open=a.cheek?ease(u,.39,.99):ease(u,.39,.989);
    visible(cheek.el,open>.01);
    if(open>.01){
      const dx=head.x+head.w*.5-(a.cheek?a.head.r:b.head.r);
      cheek.pose(pivot(398,258,0,open,.72+.28*open,dx-11*(1-open),1-open));
    }
  };
}
function turnView(a,b){
  const back=!!(a.cheek||b.cheek);
  const trim=p=>{
    if(!back)return p;
    const out=Object.fromEntries(Object.entries(p).filter(([k])=>!faceKey.test(k)&&k!=='cheek'));
    Object.defineProperty(out,'nose',{value:{x:p.head.r,y:p.head.y}});
    return out;
  };
  const view=new X.Stack(trim(a),trim(b));
  if(a.cheek&&b.cheek)new Piece(view.el,a.cheek);
  else if(back)view.details=farFace(view,a,b);
  return view;
}
Object.assign(X.sceneArt,{turnView});
})();
