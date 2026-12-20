//! 盘腿阅读与靠坐游戏。胯、膝、脚各自落位，支撑面保持在地板上。
(() => {
'use strict';
const X=window.XzMotion;
const {svg,set,mix,ease,clamp,pivot,mul,visible,Piece,prop}=X;
const {group,item,place,pose}=X.sceneArt;
Object.assign(X.sceneLayers,{thighs:'坐姿膝盖',crossing:'交叠后脚',outstretched:'前伸后脚',seat:'座具',seatShadow:'坐姿接触影'});
class Seat {
  constructor(rig,study,game){
    const behind=group(null,'seat'),legs=group(null,'thighs');
    this.feet=rig.feet[1].el.parentElement;
    this.feet.before(behind);
    rig.neck.before(legs);
    this.legs=legs;this.rig=rig;
    this.shade=svg('ellipse',{cx:296,cy:563,rx:155,ry:7,fill:'#234841'},group(behind,'seatShadow'));
    if(game)this.pouf=item(behind,'pouf');
    this.knee=[item(legs,'haunch'),item(legs,'haunch')];
    // 脚跟从站姿转入盘腿或朝前的脚心。两种坐法直接变换足弓，无重叠的半透明脚掌。
    this.both=study&&game;
    const front=group(legs,study?'crossing':'outstretched');
    this.shoes=[-1,1].map((dir,i)=>{
      const key=i?'footR':'footL',slot=svg('g',{},front),node=group(slot,key);
      const folded=study&&prop('scene-tuck',place(296+dir*(i?46:34),i?520:514,-dir*(i?8:18),-dir*1.01,.97));
      const open=game&&prop('kick',place(296+dir*95,508,dir*19,-dir*1.14,.87));
      const track=new X.Track(key,{[key]:this.both?folded:X.model(0)[key]},{[key]:open||folded});
      node.append(track.el);
      const pad=game&&new Piece(node,prop('bean'));
      const id=X.newId(),toe=X.newId();
      set(node,'id',toe);
      const cut=svg('rect',{x:0,width:600,height:300},svg('clipPath',{id},slot));
      const cover=svg('use',{href:'#'+toe,'clip-path':'url(#'+id+')'},slot);
      return {node,slot,cover,track,pad,cut,open};
    });
  }
  draw(p){
    const sit=clamp(p.sit),soft=clamp(p.lounge),rise=ease(sit,.06,.84);
    const recline=sit?soft/sit:0;
    // 餐椅等高坐姿切入地面坐姿时，膝和踝都要跟随当前胯高。两种地面坐姿各有自己的下沉量。
    const hip=Math.min(0,p.dip-22*sit+37*soft);
    visible(this.legs,rise>0);
    set(this.shade,'rx',mix(53,147+33*recline,sit));
    set(this.shade,'opacity',.15*rise);
    if(this.pouf){
      const spring=p.squeeze;
      const dy=(1-soft)*22;
      this.pouf(296,504+dy+spring*6,0,.96+spring*.026,.992-spring*.098,ease(soft,.04,.59));
    }
    // 收脚时脚跟向上，膝盖向外。当大腿遮住脚根，脚尖再翻到腹毛前面。
    for(const [i,dir] of [-1,1].entries()){
      const v=ease(sit,i?.15:.085,i?.91:.86);
      set(this.rig.shade[i],'opacity',+this.rig.shade[i].getAttribute('opacity')*(1-rise));
      const px=296+dir*mix(43,98-10*recline,v)+p.dx*.62;
      const py=mix(505,512-36*recline,v)+.13*p.squeeze+hip;
      const spread=ease(sit,.06,.69);
      this.knee[i](px,py,-dir*(8+6*recline),-dir*(.63+.42*v)*spread,(.49+.54*v)*spread,spread>0?1:0);
      const {node,slot,cover,track,pad,cut,open}=this.shoes[i];
      // 站姿脚从收腿的第一帧起就由同一条轮廓接替。腹毛前只露出这只脚已翻出的部分。
      visible(this.rig.feet[i].el,v<=0);
      const holder=v>=.57?slot:this.feet;
      if(node.parentNode!==holder)holder.append(node);
      visible(node,v>0);
      visible(cover,v>.015&&v<.57);
      if(v<=0)continue;
      const roll=this.both?ease(soft,i?.19:.04,i?.965:.835):v;
      const foot=X.box(track.s,track.d,roll);
      const bend=X.arc(roll);
      foot.x+=dir*(this.both?26:17)*bend;
      foot.y+=(this.both?-11:5)*bend;
      // 在脚踝处换到前层，先让脚尖向外，随后翻掌或交叉。
      set(cut,'y',mix(565,410,ease(v,.05,.56))+hip);
      track.render(roll,foot);
      const tap=i?p.tapR:p.tapL;
      const to=pivot(foot.x,foot.y,dir*10*tap,1,1,dir*tap*10,hip-tap*26+3*p.squeeze);
      const turn=ease(v,0,.48);
      pose(node,to.map((value,j)=>mix(this.rig.footPose[i][j],value,turn)));
      if(pad){
        const m=mul(open.m,place(-2,4,180,1.07,1.22));
        pad.pose(mul(X.fit(open,foot),m),ease(roll,.24,.89));
      }
    }
  }
}
X.Seat=Seat;
})();
