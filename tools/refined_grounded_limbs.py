"""Bind the redrawn quadruped hind limbs without changing toe contacts."""
import cv2
import numpy as np
from paths import ASSETS
from rear_leg_rig import RearLegRig,ease,over,X,Y,SIZE


def _smoothstep(values):
    values=np.clip(values,0.,1.)
    return values*values*(3.-2.*values)


def widen_forelegs(image):
    """Thicken both redrawn forelegs while keeping their shared boundary.

    The near foreleg expands leftwards and the far foreleg expands rightwards,
    so the dark separator between them stays in place; the vertical ramp
    leaves the chest and head untouched.
    """
    height,width=image.shape[:2]
    gy,gx=np.meshgrid(np.arange(height,dtype=np.float32),
                      np.arange(width,dtype=np.float32),indexing='ij')
    wx=68.+(gx+.5)/width*96.
    wy=115.+(gy+.5)/height*68.
    coords=gx.copy()
    far_pivot=140.5
    far_sample=far_pivot+(wx-far_pivot)/1.60
    far_weight=_smoothstep((wy-162.)/8.)*_smoothstep((wx-far_pivot)/1.5)
    coords+=far_weight*(far_sample-wx)*(width/96.)
    near_pivot=138.5
    near_sample=near_pivot+(wx-near_pivot)/1.32
    near_weight=(_smoothstep((wy-156.)/8.)
                 *(1.-_smoothstep((wx-near_pivot)/1.5))
                 *_smoothstep((wx-116.)/6.))
    coords+=near_weight*(near_sample-wx)*(width/96.)
    # Widen the shafts around the ink separator. The split moves slightly
    # towards the far side to leave room above the planted support paw.
    calf=_smoothstep((wy-151)/12)*(1-_smoothstep((wy-171)/8))
    split=139.5
    gain=np.where(wx<split,1.35,1.30)
    sample=split+(wx-split-1.5)/gain
    shift=calf*(sample-wx)*_smoothstep((wx-113)/8)
    coords=cv2.remap(coords,(gx+shift*(width/96.)).astype(np.float32),gy,
                     cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)
    return cv2.remap(image,coords.astype(np.float32),gy.astype(np.float32),
                    cv2.INTER_LINEAR,borderValue=(0,0,0,0))


def grounded_art():
    image=cv2.imread(str(ASSETS/'ground-limbs-refined-right.png'),cv2.IMREAD_UNCHANGED)
    yy,xx=np.where(image[:,:,3]>60)
    image=image[yy.min():yy.max()+1,xx.min():xx.max()+1].astype(np.float32)
    image[:,:,:3]*=image[:,:,3:]/255
    image=widen_forelegs(image)
    result=np.zeros((SIZE,SIZE,4),np.float32)
    result[115:183,68:164]=cv2.resize(image,(96,68),interpolation=cv2.INTER_AREA)
    return result


def tucked_torso(image):
    """Pull in the rump and lift the belly independently of the leg layers."""
    rump=_smoothstep((Y-121)/15)*(1-_smoothstep((Y-151)/14))*(1-_smoothstep((X-75)/26))
    belly=_smoothstep((Y-134)/23)*_smoothstep((X-68)/20)*(1-_smoothstep((X-109)/15))
    return cv2.remap(image,(X-3.2*rump).astype(np.float32),
                     (Y+4.4*belly).astype(np.float32),cv2.INTER_LINEAR)


class RefinedDrawingRig(RearLegRig):
    hip=(88.,147.)
    knee=(92.,158.)
    ankle=(81.,168.)
    leg_width=1.25
    paw_width=1.55
    paw_ramp=(146.,168.)

    def __init__(self,standing):
        super().__init__(standing)
        art=grounded_art()
        # Calibrate the inked hind toes to the established y=179 ground line.
        leg_art=np.zeros_like(art)
        leg_art[:-2]=art[2:]
        # The new knee points forward, the hock folds back. Keep the complete
        # small paw, with a feather only where the thigh joins the rump.
        mask=np.zeros((SIZE,SIZE),np.uint8)
        cv2.fillPoly(mask,[np.array([(70,150),(87,146),(99,154),(100,164),
                                    (92,171),(96,184),(70,184),(67,168)],np.int32)],255,cv2.LINE_AA)
        root=np.clip((Y-150)/10,0,1)
        self.near=(leg_art*(mask[:,:,None]/255)*root[:,:,None]).astype(np.float32)
        # Widen the redrawn near leg about its toe contact, with a stronger
        # flare through the compact paw so the near hind foot is visibly
        # stouter than the far support paw instead of a thin sliver. The
        # ground line and toe x=90 stay fixed.
        ramp=np.clip((Y-self.paw_ramp[0])/(self.paw_ramp[1]-self.paw_ramp[0]),0,1)
        ramp=ramp*ramp*(3-2*ramp)
        scale=self.leg_width+(self.paw_width-self.leg_width)*ramp
        widen=(90+(X-90)/scale).astype(np.float32)
        self.near=cv2.remap(self.near,widen,Y.astype(np.float32),cv2.INTER_LINEAR,
                            borderValue=(0,0,0,0))
        # The flare widens the paw leftwards only; drop bilinear spill past the
        # fixed toe so its contact stays exactly (90,179).
        calf=_smoothstep((Y-161)/7)*(1-_smoothstep((Y-170)/5))
        self.near=cv2.remap(self.near,(81+(X-81)/(1+.18*calf)).astype(np.float32),
                            Y.astype(np.float32),cv2.INTER_LINEAR)
        # Exclude the old rump fringe and the distant shin from the bent leg.
        left=np.interp(Y,[151,158,161,165,169,174],[75,73,72,66,65,67])
        right=np.interp(Y,[154,162,166,169,172],[101,101,94,88,91])
        # Reposition the painted heel edge instead of slicing off its ink.
        edge=np.argmax(self.near[:,:,3]>65,axis=1)[:,None]
        shift=np.maximum(left-edge,0)*(1-_smoothstep((X-left)/17))
        self.near=cv2.remap(self.near,(X-shift).astype(np.float32),
                            Y.astype(np.float32),cv2.INTER_LINEAR)
        self.near*=np.clip(right-X+1,0,1)[:,:,None]
        self.near*=np.where((Y>=171)&(X>90),0,1).astype(np.float32)[:,:,None]
        self.art=tucked_torso(art)

    def joints(self,t):
        rest=np.array((89.,168.))
        peak=np.array((72.,160.))
        # End on the authored ankle so the held quadruped keeps the redrawn
        # compact hind paw instead of pulling it backwards off its paint.
        landing=np.array(self.ankle,dtype=float)
        if t<=.12: target=rest
        elif t<.52: target=rest+(peak-rest)*ease((t-.12)/.40)
        elif t<.66: target=peak
        else: target=peak+(landing-peak)*ease((t-.66)/.34)
        hip=np.array(self.hip,dtype=float)
        l1=np.linalg.norm(np.array(self.knee)-hip)
        l2=np.linalg.norm(np.array(self.ankle)-self.knee)
        delta=target-hip; length=np.linalg.norm(delta); axis=delta/length
        a=(l1*l1-l2*l2+length*length)/(2*length)
        h=np.sqrt(max(0,l1*l1-a*a))
        knee=hip+a*axis-h*np.array((-axis[1],axis[0]))
        return hip,knee,target

    def near_at(self,t):
        inverse=[cv2.invertAffineTransform(m) for m in self.matrices(t)]
        maps=[np.dstack((m[0,0]*X+m[0,1]*Y+m[0,2],
                        m[1,0]*X+m[1,1]*Y+m[1,2])) for m in inverse]
        coords=maps[0].copy()
        paw=np.clip((maps[2][:,:,1]-167)/4,0,1)[:,:,None]
        for _ in range(8):
            shin=np.clip((coords[:,:,1]-156)/8,0,1)[:,:,None]
            coords=(maps[0]*(1-shin)+maps[1]*shin)*(1-paw)+maps[2]*paw
        return cv2.remap(self.near,coords.astype(np.float32),None,cv2.INTER_LINEAR)


class RefinedGroundedLimbs(RearLegRig):
    """Keep the static far leg and fold the near leg to the redraw.

    The complete far hind leg stays one fixed layer behind the torso, shrunk
    once about its support axis and ground line so it reads as the distant
    limb instead of outweighing the near leg; its visible area changes only by
    occlusion. The near leg is widened with the redrawn painting and blends
    from the standing pose into the bent leg, landing on its compact paw.
    """
    support_scale=.74
    # Reuse the redrawn compact hind paw for the distant foot: it is round,
    # clean-edged and slightly wider than the support leg column. Shift it
    # into place from the near paw below its ankle.
    far_paw_top=171
    far_paw_shift=35
    # Old hind-leg removal used to feather through the near foreleg. Keep
    # both forelegs opaque below the chest while still erasing the painted
    # rear legs to the left of this curve.
    foreleg_keep=np.array([(122,157),(121,159),(121,162),(120,164),(120,166),
                           (121,168),(124,170),(124,172),(124,174),(126,176),
                           (129,178),(130,180),(130,SIZE),(SIZE,SIZE),(SIZE,157)],np.int32)

    def __init__(self,standing):
        super().__init__(standing)
        self.drawing=RefinedDrawingRig(standing)
        self.art=self.drawing.art
        shrink=np.array([[self.support_scale,0,108*(1-self.support_scale)],
                         [0,self.support_scale,179*(1-self.support_scale)]],np.float32)
        self.support=cv2.warpAffine(self.support,shrink,(SIZE,SIZE),
                                    flags=cv2.INTER_LINEAR,borderValue=(0,0,0,0))
        # Increase the upper shaft once, tapering back to the fixed paw.
        calf=_smoothstep((Y-149)/7)*(1-_smoothstep((Y-158)/9))
        self.support=cv2.remap(self.support,(108+(X-108)/(1+.15*calf)).astype(np.float32),
                               (Y+5*(1-_smoothstep((Y-152)/13))).astype(np.float32),cv2.INTER_LINEAR)
        paw=self.drawing.near_at(1.)
        source=np.arange(SIZE)-self.far_paw_shift
        valid=(source>=0)&(source<SIZE)
        for y in range(self.far_paw_top,SIZE):
            self.support[y]=0
            self.support[y,valid]=paw[y,source[valid]]
        protect=np.zeros((SIZE,SIZE),np.uint8)
        cv2.fillPoly(protect,[self.foreleg_keep],255,cv2.LINE_AA)
        protect[170:,:124]=0
        self.body_mask=np.maximum(self.body_mask,
                                  (protect/255.).astype(np.float32)[:,:,None])

    def compose_clean(self,torso,t):
        # The torso painting owns both forelegs; keep them above the hind-leg
        # layers so a swinging near hind leg never covers a front leg.
        return over(over(self.support,self.near_at(t)),self.torso(torso))

    @staticmethod
    def signed(alpha):
        mask=(alpha>100).astype(np.uint8)
        return cv2.distanceTransform(mask,cv2.DIST_L2,3)-cv2.distanceTransform(1-mask,cv2.DIST_L2,3)

    def near_at(self,t):
        original=super().near_at(t)
        phase=ease((t-.12)/.70)
        if phase==0.: return original
        refined=self.drawing.near_at(t)
        if phase==1.: result=refined.copy()
        else:
            # One contour, never two translucent limbs overlaid.
            distance=(1-phase)*self.signed(original[:,:,3])+phase*self.signed(refined[:,:,3])
            alpha=np.clip((distance+.6)/1.2,0,1)*255
            endpoint=ease(min(phase,1-phase)/.18)
            painted=original[:,:,3] if phase<.5 else refined[:,:,3]
            alpha=painted*(1-endpoint)+alpha*endpoint
            a=original[:,:,3:]/255; b=refined[:,:,3:]/255
            color=(original[:,:,:3]*(1-phase)+refined[:,:,:3]*phase)/np.maximum(a*(1-phase)+b*phase,.001)
            result=np.dstack((color*(alpha[:,:,None]/255),alpha)).astype(np.float32)
        # Keep the redrawn compact paw; blending the wide standing paw back in
        # after the fold made the grounded hind foot look stretched backwards.
        return result
