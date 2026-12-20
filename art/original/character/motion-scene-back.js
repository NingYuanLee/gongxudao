//! 半背作画、全背观星。画架和支架都固定在地面，笔尖与镜筒各有自己的转动中心。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,move,pivot,point,mix,ease,arc,clamp}=X;
const {group,pose,place,item,wave,hold,bounce,release,settle,shadow,lerpPoint}=X.sceneArt;
const jobs=X.sceneJobs;
function back(p,angle,x){
  p.yaw=p.headYaw=p.tailYaw=angle;p.travel=x;
  p.order=['back','front'];
}
function returnArms(p,x,y,bx,by){
  const cross=1-ease(p.yaw,2.12,2.95);
  // 作画的右爪先转到胸腹后面，再从侧面露出。全背观星起始两爪都在背毛后。
  p.expose=[cross,Math.max(p.order[1]==='front'?1-cross:0,ease(p.exit,.615,.826))];
  release(p,0,303,419,2,19);
  release(p,1,x-p.travel,y,bx,by);
}
jobs.paint=(actor,far,spark)=>{
  const rest=group(far,'studio'),easel=item(rest,'easel');
  const mark=shadow(rest,485,114);
  const rainbow=['#f0734e','#fcb944','#36a994'].map((color,i)=>svg('path',{
    'data-drawing':'虹色'+i,stroke:color,'stroke-width':7.2,fill:'none'},rest));
  const dish=item(rest,'palette');
  const brush=item(actor.load,'paintbrush');
  const patch=svg('path',{fill:'none',stroke:'#f47b50','stroke-width':5,'data-drawing':'调色'},rest);
  set(mark,'opacity',.13);
  easel(488,407,0,1.18,1.19);
  const plate=place(459,461,-5,.926,.592);
  dish(459,461,-5,.926,.592);
  const red=point(plate,-35,-11);
  return(p,t,b)=>{
    const dip=b?hold(t,.067,.344,.654,.921):hold(t,.004,.091,.128,.239);
    const work=b?0:hold(t,.122,.244,.798,.974);
    const u=b?0:ease(t,.24,.778);
    const stir=wave(t,4)*dip,coil=wave(t,4,.25)*dip;
    const lift=arc(t,.761,.969),look=b?arc(t,.646,.945):lift;
    back(p,3,-86);
    p.lean=2+6*work*u+2.3*dip-4*look;
    p.curl=7+5*dip+5*u*work;p.nod=5+9*dip-6*look;
    p.tilt=-3+6*dip-6*work*(1-u)-3*look;
    p.hx=4*work+6*dip;p.tail+=-5*work+5*wave(t,2);
    p.earR+=4*look;p.shoulder=3*dip-6*arc(u);
    settle(p);
    const alpha=1-ease(p.exit,.071,.369);
    set(rest,'opacity',alpha);
    // 每一笔是原二次曲线的前段。终点、切线和画笔的红色笔锋用相同的参数。
    const tx=454+97*u,ty=365-186*u*(1-u);
    for(const [i,line] of rainbow.entries()){
      const y=365+7*i;
      set(line,'d','M454 '+y+'Q'+(454+48.5*u)+' '+(y-93*u)+' '+tx+' '+(ty+7*i));
      set(line,'opacity',u>0?.98*(1-ease(t,.853,.988)):0);
    }
    const color=[red[0]+5*stir,red[1]+3.4*coil];
    set(patch,'d','M'+red+'Q'+[red[0]+4,red[1]-3]+' '+color);
    set(patch,'opacity',dip);
    const start=[430-12*look,390-17*look];
    const tip=lerpPoint(lerpPoint(start,[tx,ty],work),color,dip);
    const a=-22+13*work-12*arc(u)+49*dip+3*stir-14*look;
    const length=.863+work*(.032+.18*u);
    const pt=point(place(0,0,a,length,1),129,-1);
    const x=tip[0]-pt[0],y=tip[1]-pt[1];
    brush(x-p.travel,y,a,length,1,1-ease(p.exit,.064,.287));
    returnArms(p,x,y,5-10*work,24+9*work);
  };
};
jobs.stars=(actor,far,spark)=>{
  const sky=group(far,'sky'),moon=item(sky,'moon');
  const dots=Array.from({length:6},()=>item(sky,'speck'));
  const trail=svg('path',{'data-drawing':'流星尾迹',stroke:'#ed9c40','stroke-width':4,fill:'none'},sky);
  const star=item(sky,'speck');
  const stand=group(far,'observatory'),shade=shadow(stand,470,99);
  const tripod=item(stand,'tripod'),scope=item(stand,'scope');
  const handle=svg('g',{'data-zone':'lever'},stand);
  svg('path',{d:'M470 253L419 311',stroke:'#183b3b','stroke-width':19},handle);
  svg('path',{d:'M467 256L419 311',stroke:'#c38f50','stroke-width':10},handle);
  svg('circle',{cx:419,cy:311,r:12,fill:'#d79943',stroke:'#183b3b','stroke-width':4},handle);
  set(shade,'opacity',.13);tripod(470,235,0,1.025,329/319);
  moon(52,53,-7,.876);
  return(p,t,b)=>{
    const seek=b?0:hold(t,.064,.293,.697,.973),scan=seek*wave(t,1);
    const show=b?hold(t,.097,.353,.751,.958):0;
    const shoot=b?ease(t,.145,.749):0,pointing=b?arc(t,.288,.84):0;
    back(p,4,-39);
    p.order=['back','back'];
    // 全背举爪，肩窝压进背毛，近肘贴着背部外缘转动。
    p.insetR=32*(1-ease(p.exit,.08,.49));
    p.lean=3+5.3*seek-3*show;p.hx=8+12*seek+3*scan+8*show*(shoot-.5);
    p.curl=4+6*seek-6*show;p.nod=-6+7*seek-14*show;
    p.tilt=3+4*seek+3*scan+show*(-12+17*shoot);
    p.tail+=3*wave(t,2)-6*seek-9*pointing;
    p.earL+=-5*show;p.earR+=9*show-5*scan;
    settle(p);
    const alpha=1-ease(p.exit,.072,.36);
    set(stand,'opacity',alpha);set(sky,'opacity',alpha);
    const spots=[[147,-43],[364,-29],[481,61],[589,18],[45,198],[565,265]];
    dots.forEach((paint,i)=>{
      const k=.46+.55*bounce(t,1+i%3);
      paint(...spots[i],-6+14*i,k,k);
    });
    // 目镜朝向耳下，物镜从云台指向右上方的星光。调整镜筒时支架不移动。
    const tilt=-34-9*seek+6*scan-7*show;
    const [dx,dy]=point(place(0,0,tilt,-1.28,1.17),-59,20);
    scope(470-dx,235-dy,tilt,-1.28,1.17);
    const roll=6*seek+5*scan;
    const adjust=pivot(470,253,roll);
    pose(handle,adjust);
    const [x,y]=point(adjust,421,309);
    returnArms(p,mix(x,408,pointing),mix(y,270,pointing),11,29-7*pointing);
    const tx=86+526*shoot,ty=-55+139*shoot*shoot;
    set(trail,'d','M'+[tx-96,ty-45*shoot]+'Q'+[tx-47,ty-25*shoot]+' '+[tx,ty]);
    const power=b?hold(t,.148,.265,.64,.782):0;
    set(trail,'opacity',.86*power);
    star(tx,ty,56*shoot,1.65,1.65,power);
  };
};
Object.assign(X.sceneLayers,{studio:'画架与调色盘',sky:'月亮与星空',observatory:'望远镜与三脚架',lever:'调焦手柄',cheek:'近侧脸颊毛'});
})();
