//! Drives the same poses as the art viewer from the desktop clock. The host owns input and timing.
(() => {
'use strict';
const X=XzMotion;
const {clamp}=X;
let activeKey,clip;
function build(mode,a,b,name,expr,flags,tuck){
 if(mode===5){
   if(name==='pullHome')return X.pullHome();
   if(name==='shyHome')return X.shyHome();
   if(name==='puffUp')return X.puffUp();
   if(name==='homeVeil')return {el:X.svg('g',{'data-home':'behind-curtain'}),render(){}};
   return name==='cujuRise'||name==='homeRise'?X.cujuRise(name==='homeRise'):X.cuju();
 }
  if(mode===0){
    const make=()=>{
      if(name==='climbOut'||name==='climbIn')return X.climb(name==='climbIn');
      if(name==='walkTo')return X.walkTo(a===17?1:-1);
      if(name==='peek')return X.peek(a,tuck);
      if(a===b)return X.followRig(a,tuck,expr);
      const target=X.blend(a,b,!!(flags&1),!!(flags&2),tuck);
      const render=target.render;
      target.render=(t,live)=>render(t,live?{gaze:live.slice(0,2),close:live[2],live}:undefined);
      return target;
    };
    if(expr<0)return make();
    // Project throughout the clip, including portions assembled lazily during a turn.
    return X.changeFace(expr,make);
  }
  const action=X.buildMove({mode,start:a,end:b,route:[a,b],clip:name},expr);
  if(mode===1)action.el.querySelector('[data-part="bubble"]')?.remove();
  return action;
}
globalThis.drawCharacter=([mode,a,b,expr,flags],name,tuck,t,live)=>{
  const key=[mode,a,b,name,expr,flags,tuck].join('/');
  if(key!==activeKey){
    if(clip){
      clip.el.detach();
      clip=null;
      activeKey=null;
    }
    clip=build(mode,a,b,name,expr,flags,tuck);
    if(tuck&&mode!==5)clip=X.perch(clip,a,false);
    activeKey=key;
  }
  clip.render(clamp(t),live);
  // The island provides its own nine-slice speech bubble and text in a separate click-through window.
  return clip.el.xml();
};
})();
