//! 洞外长按。吸气、吞咽、肚皮受力和交替拍击分轨；松手时沿当前一口气呼出。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,ease,arc,clamp,mix,pivot,matrix}=X;
const move=(el,m)=>set(el,'transform',matrix(m));
function puffUp(){
  const rig=new X.FeelingRig(0,0),f=rig.face.parts;
  // 鼓起的是肚皮，肩口保持在领巾下，避免胸毛放大后从肩峰穿出。
  const edge=X.newId(),mask=svg('clipPath',{id:edge},rig.scales);
  svg('path',{d:'M231 296H354Q366 339 382 371L405 420L416 539H174L184 420L208 371Q221 339 231 296Z'},mask);
  const bellyFur=svg('g',{'clip-path':'url(#'+edge+')'});
  rig.chest.el.before(bellyFur);bellyFur.append(rig.chest.el);
  const lips=svg('g',{'data-joint':'sip'},rig.head);
  const paint=(d,fill,parent=lips)=>svg('path',{d,fill},parent);
  // 嘴角向内收成一枚小圆口，露一点舌尖和唇下的暖色。
  paint('M-13 7Q-1 16 13 7Q7 16 0 15Q-10 15-13 7Z','#edaf83');
  paint('M-17 -3Q-12 1-10-2C-5-13 7-12 11-3Q14 0 17-3Q16 3 12 3C10 15-9 16-12 3Q-16 3-17-3Z','#392a26');
  paint('M-8 0C-7-8 6-8 8 0C9 10-8 10-8 0Z','#813a32');
  paint('M-7 4Q0-1 7 4C4 9-5 10-7 4Z','#f88875');
  paint('M-5 5Q-2 2 2 4Q-2 4-5 6Z','#ffcfac');
  const air=svg('g',{'data-joint':'air'},rig.head);
  const streams=[-1,1].map(sign=>{
    const wing=svg('g',{transform:'translate(297 289) scale('+sign+' 1)'},air);
    const lines=svg('g',{},wing);
    const wind=(d,w,color)=>svg('path',{d,fill:'none',stroke:color,'stroke-linecap':'round','stroke-width':w},lines);
    for(const [d,w] of [['M13 2Q49 9 84-9C110-23 132-21 148-9',5.4],
        ['M31 11Q76 23 112 7',3.7],['M88-22Q113-36 136-33',3.2]]){
      wind(d,w+3,'#469f90');wind(d,w,'#f0ffec');
    }
    const dot=svg('g',{},wing);
    svg('ellipse',{cx:0,cy:0,rx:7.6,ry:6.9,fill:'#a0e5dc',stroke:'#428e87','stroke-width':2.5},dot);
    svg('ellipse',{cx:-2.5,cy:-2.6,rx:2.5,ry:1.6,fill:'#fffbee'},dot);
    return {lines,dot};
  });
  // 松手的一股气从嘴边向斜下方喷出，先拉长再分成两团，避开眼睛。
  const puff=svg('g',{'data-joint':'exhale'},rig.head);
  const breeze=(d,w,c)=>svg('path',{d,stroke:c,'stroke-width':w,'stroke-linecap':'round',fill:'none'},puff);
  for(const [s,w] of [['M17 1Q51 12 132 2',8],['M44 17Q87 25 129 17',5],['M78 -6Q115 -1 141 -12',4]]){
    breeze(s,w+3.5,'#459589');breeze(s,w,'#fffdee');
  }
  svg('path',{d:'M109 5C124 1 130-5 135-13Q150-37 171-22C189-50 223-24 210-2C238 13 218 49 195 36Q181 55 161 33Q133 39 130 17Z',
    stroke:'#458e84','stroke-width':4,fill:'#d2f3e7'},puff);
  paint('M134 -4Q150-30 173-12C182-40 221-20 199-1Q200-23 178-8L170-2Q153-16 134-4Z','#fffef1',puff);
  paint('M147 22Q182 24 187 10Q185 23 208 19Q191 32 182 23Q165 33 147 22Z','#a6e0d5',puff);
  const taps=[0,1].map(()=>{
    const mark=svg('g',{'data-drawing':'肚皮轻拍'},rig.hands);
    paint('M0 0Q7-11 14-12Q10-4 0 0ZM5 6Q15 2 21 6Q13 10 5 6ZM3 12Q12 14 14 22Q6 19 3 12Z','#dd8a42',mark);
    return mark;
  });
  const el=rig.el;
  set(el,'data-gesture','inflate');
  function render(_,live){
    const [seconds,out]=live,release=out>=0;
    const t=(seconds%1.04)/1.04;
    const on=ease(seconds,0,.21),keep=release?1-ease(out,0,.19):1;
    const breathe=arc(t,0,.55),swallow=arc(t,.36,.69);
    const blow=release?1-ease(out,.08,.32):0;
    const recoil=release?arc(out,0,.2):0;
    const full=(.48*on+.52*ease(seconds,.16,1.54))*keep;
    const hands=on*(release?1-ease(out,.025,.31):1);
    const left=arc(t,.26,.526)*hands,right=arc(t,.697,.965)*hands;
    const belly=full*(.86+.20*arc(t,.185,.773)-.141*(left+right));
    const gulp=on*keep*swallow;
    const suck=on*(release?0:breathe);
    const p=X.moodPose(0);
    p.breath=13.3*belly;
    p.curl=3.7*gulp-3.5*belly+7*recoil;
    p.lean=1.25*(right-left);
    p.tilt=1.4*(left-right)+2.6*recoil;
    p.nod=5*suck-7*gulp-4*belly+6*recoil;
    p.shoulder=-6*suck+3*gulp;
    p.stance=8*full;
    p.bell=7*(left-right)+4*gulp-10*recoil;
    p.tail=6*gulp-5*suck+8*recoil-3*belly;
    for(const [i,key] of ['L','R'].entries()){
      const pat=i?right:left,up=hands*arc(t,i?.49:.06,i?.836:.412);
      p[key]=[210-18*hands-7*up+6*pat,399+9*hands-12*up+8*pat,
        -9-36*hands+21*up-19*pat,43+8*hands,0];
      const sign=i?-1:1;
      move(taps[i],[sign,0,0,1,i?319:273,431+4*pat]);
      set(taps[i],'opacity',ease(pat,.42,.95));
    }
    rig.draw(p,0);
    // 胸腹毛随饱满度向两边展开，拍击时朝受力点的另一侧让开。
    rig.chest.turn(0,.5,.78,3.1*(left-right),6*full,1+.58*belly,1+.09*belly);
    const purse=on*(release?1-ease(out,.17,.36):1-.43*swallow);
    f.mouth.pose(pivot(297,288,0,1-.75*purse,1),1-ease(purse,.13,.52));
    move(lips,pivot(0,0,0,.56+.35*purse+.46*blow,.64+.48*suck+.42*blow,297,289+2*gulp));
    set(lips,'opacity',ease(purse,.18,.54));
    f.nose.turn(0,.5,.5,0,-2*suck+1.5*gulp,1-.07*suck,1+.045*gulp);
    const blink=clamp(.32*suck+.94*gulp+.88*recoil);
    const jet=ease(out,0,.175);
    move(puff,pivot(0,0,23-9*jet,.18+.92*jet,.34+.66*jet,302+28*ease(out,.122,.3),292));
    set(puff,'opacity',on*ease(out,0,.031)*(1-ease(out,.15,.308)));
    for(const [i,key] of ['L','R'].entries()){
      const eye=f['eye'+key],sign=i?1:-1;
      X.look(eye,-sign*2.4*full,5*full);
      X.blinkEye(eye,blink);
      f['spot'+key].turn(sign*(7*suck-12*recoil),.5,.5,-sign*2*suck,-4*suck+4*gulp);
      X.rotateEar(f['ear'+key],4*suck-7*gulp+13*recoil);
      const {lines,dot}=streams[i];
      const slide=1-ease(t,.034,.505);
      const v=suck*(i?.62:.77);
      move(lines,pivot(0,0,i?24:18,.24+.30*slide,.6,9+34*slide,3+11*slide));
      set(lines,'opacity',v);
      move(dot,pivot(0,0,0,.77,.77,26+65*slide,11+(i?14:29)*slide));
      set(dot,'opacity',v);
    }
    f.tuft.turn(-4*gulp+7*recoil,.5,.8);
  }
  return {el,render};
}
X.puffUp=puffUp;
})();
