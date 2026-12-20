"""Bake the six requested direct half-side body transitions."""
import cv2
import numpy as np
from bake_upper import side_shape, ASSETS, SIZE, grid, warp, normalized, load, solver
from rear_leg_rig import standing_world
from refined_grounded_limbs import RefinedGroundedLimbs

SIDE=96
BETWEEN=30
COUNT=8*BETWEEN+2
atlas=np.zeros((((COUNT+3)//4)*SIDE,4*SIDE,4),np.uint8)
parts=load('aligned-rig-parts')
new=cv2.imread(str(ASSETS/'half-side-toe-body-right.png'),cv2.IMREAD_UNCHANGED)
if new is None or new.shape[2] != 4: raise RuntimeError('Missing transparent half-side body')
alpha=new[:,:,3]
y,x=np.where(alpha>60)
new=new[y.min():y.max()+1,x.min():x.max()+1].astype(np.float32)
new[:,:,:3]*=new[:,:,3:]/255
def widen_half_side_near_leg(image):
    """Bring the half-side near hind leg up to the unified paw thickness.

    The 01/09 painting's near hind paw was only about 18-19 units wide while
    the full-side and grounded poses sit near 24. Widen the lower leg 1.28x
    about its toe-side edge so the near toe contact and ground line stay put
    while the heel thickens; leave the forepaw and the gap between the legs
    untouched.
    """
    scale=1.28
    pivot=69.
    x,y=grid[:,:,0],grid[:,:,1]
    def smooth(value):
        value=np.clip(value,0,1)
        return value*value*(3-2*value)
    weight=smooth((y-150)/20)*(1-smooth((x-78)/12))
    sample=pivot+(x-pivot)/scale
    coords=grid.copy()
    coords[:,:,0]+=weight*(sample-x)
    side_shape(coords,x,y,0.)
    calf=smooth((y-125)/24)*(1-smooth((y-156)/18))
    coords[:,:,0]+=calf*(1-smooth((x-68)/14))*(44-x)*.14
    return cv2.remap(image,coords.astype(np.float32),None,cv2.INTER_LINEAR,
                    borderValue=(0,0,0,0))


right=cv2.resize(new,(SIZE,SIZE),interpolation=cv2.INTER_AREA)
right=widen_half_side_near_leg(right)
left=right[:,::-1].copy()
front=normalized(parts,None,12,True)[0]
front_lean_right=normalized(parts,None,13,True)[0]
upper_right=normalized(parts,None,15,True)[0]
upper_left=normalized(parts,None,9,True,True)[0]
lean_left=normalized(parts,None,11,True,True)[0]
outer_source=standing_world(load('direct-down-body'))
outer_rig=RefinedGroundedLimbs(outer_source)
outer_world=outer_rig.compose(outer_source,0.)
outer_right=cv2.resize(outer_world[102:180,56:137],(SIZE,SIZE),interpolation=cv2.INTER_LINEAR)
outer_left=outer_right[:,::-1].copy()

def paw_contacts(image):
    """Bottommost visible toe of each hind paw in normalized coordinates."""
    alpha=image[:,:,3]
    result=[]
    for first,last in ((0,85),(100,175)):
        yy,xx=np.where(alpha[:,first:last]>60)
        if not len(yy): raise ValueError('A hind paw is missing')
        bottom=int(yy.max())
        toes=xx[yy>=bottom-3]+first
        result.append((float(toes.max()),float(bottom)))
    return result

FRONT_CONTACTS=paw_contacts(front)
MIRRORED_FRONT_CONTACTS=paw_contacts(front[:,::-1])

def pin_contacts(image, width, strength=1., reference=FRONT_CONTACTS):
    """Translate each connected paw locally without narrowing or stretching it.

    Contacts are measured in the same fixed world coordinates used by the
    renderer; the heel and leg remain free to flex above the planted toe.
    """
    contacts=paw_contacts(image)
    target=[(96+(x-96)*74/width,y) for x,y in reference]
    x,y=grid[:,:,0],grid[:,:,1]
    coords=grid.copy()
    leg_weight=np.clip((y-137)/25,0,1)
    # Separate the two legs; preserve each paw as a rigid translated patch.
    split=np.clip((x-84)/24,0,1)
    for i,(current,desired) in enumerate(zip(contacts,target)):
        mask=leg_weight*((1-split) if i==0 else split)*strength
        coords[:,:,0]+=mask*(current[0]-desired[0])
        coords[:,:,1]+=mask*(current[1]-desired[1])
    return cv2.remap(image,coords,None,cv2.INTER_LINEAR,borderMode=cv2.BORDER_CONSTANT)

def gray(image):
    return (cv2.cvtColor(image[:,:,:3],cv2.COLOR_BGR2GRAY)+32*(1-image[:,:,3]/255)).clip(0,255).astype(np.uint8)

def morph_contour(start,end,flows,t,blend_color=False):
    """Move both drawings into place and interpolate one solid silhouette."""
    frames=[]
    for source,flow,distance in ((start,flows[0],t),(end,flows[1],1-t)):
        flow=flow.copy()
        magnitude=np.linalg.norm(flow,axis=2,keepdims=True)
        flow*=np.minimum(1,18/np.maximum(1,magnitude))
        coords=grid.copy()
        for _ in range(4): coords=grid-distance*warp(flow,coords)
        frames.append(cv2.remap(source,coords,None,cv2.INTER_LINEAR))
    a,b=frames
    def signed_distance(image):
        mask=(image[:,:,3]>100).astype(np.uint8)
        return cv2.distanceTransform(mask,cv2.DIST_L2,3)-cv2.distanceTransform(1-mask,cv2.DIST_L2,3)
    alpha=np.clip(((1-t)*signed_distance(a)+t*signed_distance(b)+0.6)/1.2,0,1)*255
    aa=a[:,:,3:4]/255; ba=b[:,:,3:4]/255
    ca=a[:,:,:3]/np.maximum(aa,0.001); cb=b[:,:,:3]/np.maximum(ba,0.001)
    # Do not superimpose two different foreleg outlines inside the silhouette.
    # Where both paintings overlap, select one aligned painting; use the
    # other only to fill uncovered contour pixels.
    if blend_color:
        wa=(1-t)*aa; wb=t*ba
        color=(ca*wa+cb*wb)/np.maximum(wa+wb,.001)
    else:
        color=np.where(aa>0.05,ca,cb) if t<0.5 else np.where(ba>0.05,cb,ca)
    result=np.empty_like(a); result[:,:,3]=alpha
    result[:,:,:3]=color*(alpha[:,:,None]/255)
    return result

def put(index,image):
    image=image.copy()
    image[:,:,:3]*=255/np.maximum(1,image[:,:,3:])
    image=cv2.resize(image.clip(0,255),(92,92),interpolation=cv2.INTER_AREA).round().astype(np.uint8)
    row,col=divmod(index,4)
    atlas[row*SIDE+2:row*SIDE+94,col*SIDE+2:col*SIDE+94]=image

for edge,(start,end) in enumerate([(front,right),(upper_right,right),(front,left),(upper_left,left),(outer_right,right),(outer_left,left),
                                  (front_lean_right,right),(lean_left,left)]):
    if edge in (4,5):
        # Rebuilt below as a stepping animation on the shared world canvas.
        continue
    midpoint=front_lean_right if edge==0 else front_lean_right[:,::-1].copy()
    pairs=[(start,midpoint),(midpoint,end)] if edge in (0,2) else [(start,end)]
    all_flows=[]
    for first,last in pairs:
        flows=[solver.calc(gray(first),gray(last),None),solver.calc(gray(last),gray(first),None)]
        all_flows.append([cv2.GaussianBlur(flow,(0,0),5) for flow in flows])
    for k in range(1,BETWEEN+1):
        progress=k/(BETWEEN+1)
        t=progress*progress*(3-2*progress) if edge in (0,2) else progress
        if edge in (0,2):
            stage=min(int(t*2),1)
            phase=t*2-stage
            frame=morph_contour(*pairs[stage],all_flows[stage],phase)
        elif edge in (1,3,6,7):
            frame=morph_contour(start,end,all_flows[0],t,blend_color=True)
        else:
            flows=all_flows[0]
            reverse=t>0.5
            source=end if reverse else start
            flow=flows[int(reverse)].copy()
            magnitude=np.linalg.norm(flow,axis=2,keepdims=True)
            flow*=np.minimum(1,18/np.maximum(1,magnitude))
            distance=1-t if reverse else t
            coords=grid.copy()
            for _ in range(4): coords=grid-distance*warp(flow,coords)
            frame=cv2.remap(source,coords,None,cv2.INTER_LINEAR)
        # 00 starts with both contact points planted. Other neighboring poses
        # may have their own feet, so converge to the same contact at 01/09.
        is_left=edge in (2,3,5,7)
        if is_left: frame=frame[:,::-1].copy()
        base_width={0:74,1:69,2:74,3:69,4:81,5:81,6:74,7:74}[edge]
        width=base_width*(1-progress)+78*progress
        reference=MIRRORED_FRONT_CONTACTS if is_left else FRONT_CONTACTS
        for _ in range(3 if edge in (0,2) else 1):
            frame=pin_contacts(frame,width,1. if edge in (0,2) else t,reference)
        if is_left: frame=frame[:,::-1].copy()
        index=edge*BETWEEN+k-1 if edge<6 else 6*BETWEEN+2+(edge-6)*BETWEEN+k-1
        put(index,frame)
# --- Outer side arcs (01<->17, 09<->25) --------------------------------
# The renderer draws these 96-pixel strips inside a side-pose box whose
# width moves from 81 (full-side) to 78 (half-side). Author the animation on
# the shared 192-world canvas and project each cel back through that box so
# the ends match the held frames in screen size.
def arc_gray(image):
    return (cv2.cvtColor(image[:,:,:3],cv2.COLOR_BGR2GRAY)+32*(1-image[:,:,3]/255)).clip(0,255).astype(np.uint8)

def arc_morph(first,last,forward,backward,phase,single_painting=False,soft_endpoints=False,color_window=None):
    warped=[]
    for source_id,(source,flow,distance) in enumerate(((first,forward,phase),(last,backward,1-phase))):
        flow=flow.copy()
        length=np.linalg.norm(flow,axis=2,keepdims=True)
        flow*=np.minimum(1,20/np.maximum(1,length))
        coords=grid.copy()
        for _ in range(4): coords=grid-distance*warp(flow,coords)
        warped.append(cv2.remap(source,coords.astype(np.float32),None,cv2.INTER_LINEAR))
    a,b=warped
    def distance(image):
        mask=(image[:,:,3]>100).astype(np.uint8)
        return (cv2.distanceTransform(mask,cv2.DIST_L2,3)
                -cv2.distanceTransform(1-mask,cv2.DIST_L2,3))
    signed=(1-phase)*distance(a)+phase*distance(b)
    alpha=np.clip((signed+0.6)/1.2,0,1)*255
    if soft_endpoints:
        q=float(np.clip(min(phase,1-phase)/.18,0,1))
        q=q*q*(3-2*q)
        endpoint_alpha=a[:,:,3] if phase<.5 else b[:,:,3]
        alpha=endpoint_alpha*(1-q)+alpha*q
    aa=a[:,:,3:4]/255; ba=b[:,:,3:4]/255
    ca=a[:,:,:3]/np.maximum(aa,0.001); cb=b[:,:,:3]/np.maximum(ba,0.001)
    if single_painting and color_window:
        w=float(np.clip((phase-(.5-color_window/2))/color_window,0,1))
        wa=(1-w)*aa; wb=w*ba; both=wa+wb
        color=np.where(both>0.02,(ca*wa+cb*wb)/np.maximum(both,0.001),
                       np.where(aa>0.05,ca,cb))
    elif single_painting:
        color=np.where(aa>0.05,ca,cb) if phase<0.5 else np.where(ba>0.05,cb,ca)
    else:
        wa=(1-phase)*aa; wb=phase*ba
        color=(ca*wa+cb*wb)/np.maximum(wa+wb,0.001)
    result=np.empty_like(a)
    result[:,:,3]=alpha
    result[:,:,:3]=color*(alpha[:,:,None]/255)
    return result

def load_sheet_panels(name):
    sheet=cv2.imread(str(ASSETS/(name+'.png')),cv2.IMREAD_COLOR)
    if sheet is None: raise RuntimeError(f'Missing {name}.png')
    height,width=sheet.shape[:2]
    panels=[]
    for row in range(2):
        for col in range(3):
            x0=int(col*width/3); x1=int((col+1)*width/3)
            y0=int(row*height/2); y1=int((row+1)*height/2)
            cell=sheet[y0:y1,x0:x1]
            b,g,r=cell[:,:,0].astype(int),cell[:,:,1].astype(int),cell[:,:,2].astype(int)
            spread=np.maximum(np.maximum(b,g),r)-np.minimum(np.minimum(b,g),r)
            nearwhite=(b>236)&(g>236)&(r>236)&(spread<22)
            raw=nearwhite.astype(np.uint8)*255
            _,labels=cv2.connectedComponents(raw,connectivity=4)
            border=set(np.unique(np.concatenate([labels[0],labels[-1],labels[:,0],labels[:,-1]])).tolist())
            background=np.isin(labels,list(border))&(raw>0)
            alpha=(~background).astype(np.uint8)*255
            count,components,stats,_=cv2.connectedComponentsWithStats(alpha,8)
            keep=np.zeros_like(alpha)
            for i in range(1,count):
                if stats[i,cv2.CC_STAT_AREA]>120: keep[components==i]=255
            ys,xs=np.where(keep>60)
            crop=cell[ys.min():ys.max()+1,xs.min():xs.max()+1].astype(np.float32)
            mask=keep[ys.min():ys.max()+1,xs.min():xs.max()+1].astype(np.float32)/255.
            crop*=mask[:,:,None]
            panels.append(np.dstack([crop,mask*255.]).astype(np.float32))
    return panels

def place_panel(panel,rect):
    x0,y0,x1,y1=rect
    width=max(1,int(round(x1-x0))); height=max(1,int(round(y1-y0)))
    tile=cv2.resize(panel,(width,height),interpolation=cv2.INTER_AREA)
    out=np.zeros((SIZE,SIZE,4),np.float32)
    left=int(round(x0)); top=int(round(y0))
    xa=max(0,left); ya=max(0,top); xb=min(SIZE,left+width); yb=min(SIZE,top+height)
    if xa<xb and ya<yb:
        out[ya:yb,xa:xb]=tile[ya-top:yb-top,xa-left:xb-left]
    return out

def placed_half_hold(image):
    matrix=np.array([[78./SIZE,0,57.],[0,78./SIZE,178.-.98*78]],np.float32)
    return cv2.warpAffine(image,matrix,(SIZE,SIZE),flags=cv2.INTER_LINEAR,
                          borderMode=cv2.BORDER_CONSTANT,borderValue=(0,0,0,0))

def half_world_cell(image,progress):
    width=81.-3.*progress
    sx=SIZE/width; sy=SIZE/78.
    top=178.-.98*78.
    matrix=np.array([[sx,0,-(96.-width/2.)*sx],
                     [0,sy,-top*sy]],np.float32)
    return cv2.warpAffine(image,matrix,(SIZE,SIZE),flags=cv2.INTER_LINEAR,
                          borderMode=cv2.BORDER_CONSTANT,borderValue=(0,0,0,0))

right_hold=pin_contacts(right,78)
left_hold=pin_contacts(right,78,reference=MIRRORED_FRONT_CONTACTS)[:,::-1].copy()
sheet_panels=load_sheet_panels('side-step-sheet')
side_rects=[(57.-i/5.,102.,135.+2.*i/5.,180.) for i in range(6)]
placed_panels=[]
for i,(panel,rect) in enumerate(zip(sheet_panels,side_rects)):
    frame=place_panel(panel,rect)
    x0,y0,x1,y1=rect
    scale=np.array([(x1-x0)/SIZE,(y1-y0)/SIZE],np.float32)
    local=(grid-np.array([x0,y0],np.float32))/scale
    offset=side_shape(local.copy(),local[:,:,0],local[:,:,1],i/5.)-local
    placed_panels.append(cv2.remap(frame,grid+offset*scale,None,cv2.INTER_LINEAR))
start_right=placed_half_hold(right_hold)
end_right=outer_world.copy()
start_left=placed_half_hold(left_hold)
end_left=outer_world[:,::-1].copy()
def write_side_arc(edge,keys):
    pairs=list(zip(keys,keys[1:]))
    flows=[]
    for first,last in pairs:
        pair=[solver.calc(arc_gray(first),arc_gray(last),None),
              solver.calc(arc_gray(last),arc_gray(first),None)]
        flows.append([cv2.GaussianBlur(flow,(0,0),4) for flow in pair])
    for i in range(BETWEEN):
        progress=(i+1)/(BETWEEN+1)
        t=1.-progress
        if t<=0.: frame=keys[0].copy()
        elif t>=1.: frame=keys[-1].copy()
        else:
            u=t*t*(3-2*t)
            q=u*len(pairs); stage=min(int(q),len(pairs)-1); phase=q-stage
            frame=arc_morph(pairs[stage][0],pairs[stage][1],*flows[stage],phase,
                            single_painting=True,soft_endpoints=True,color_window=.05)
        put(edge*BETWEEN+i,half_world_cell(frame,progress))
placed_panels[0]=start_right
placed_panels[-1]=end_right
write_side_arc(4,placed_panels)
write_side_arc(5,[start_left]+[panel[:,::-1].copy() for panel in placed_panels[1:-1]]+[end_left])
put(6*BETWEEN,right_hold)
put(6*BETWEEN+1,left_hold)
assert cv2.imwrite(str(ASSETS/'half-side-transitions.png'),atlas)
