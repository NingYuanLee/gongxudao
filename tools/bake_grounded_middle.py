"""Build the 04–06 grounded body cels in one world-coordinate canvas."""
import cv2
import numpy as np
from bake_upper import ASSETS, normalized, load, solver, grid, warp
from refined_grounded_limbs import RefinedGroundedLimbs

SIDE=192
N=30
COUNT=14*N+6
sheet=np.zeros((((COUNT+3)//4)*SIDE,4*SIDE,4),np.uint8)
parts=load('aligned-rig-parts')

def read_sprite(name):
    image=cv2.imread(str(ASSETS/name),cv2.IMREAD_UNCHANGED)
    y,x=np.where(image[:,:,3]>60)
    image=image[y.min():y.max()+1,x.min():x.max()+1].astype(np.float32)
    image[:,:,:3]*=image[:,:,3:]/255
    return image

def aligned_sprites(names):
    """Crop same-sized key drawings with one shared crop, preserving scale."""
    images=[cv2.imread(str(ASSETS/name),cv2.IMREAD_UNCHANGED) for name in names]
    if any(image is None or image.shape!=images[0].shape for image in images):
        raise ValueError('Step keys need the same canvas size')
    mask=np.maximum.reduce([image[:,:,3] for image in images])>60
    y,x=np.where(mask); crop=np.s_[y.min():y.max()+1,x.min():x.max()+1]
    result=[]
    for image in images:
        image=image[crop].astype(np.float32)
        image[:,:,:3]*=image[:,:,3:]/255
        result.append(image)
    return result

def world(image,left,top,width,height):
    out=np.zeros((192,192,4),np.float32)
    width,height=round(width),round(height)
    left,top=round(left),round(top)
    tile=cv2.resize(image,(width,height),interpolation=cv2.INTER_AREA)
    out[top:top+height,left:left+width]=tile
    return out

def sprite_tile(atlas, index):
    # Source atlases (direct-down-body, half-side-transitions) stay on 96
    # cells; the grounded atlas itself is baked at 192 cells for native
    # 192-world sharpness.
    y,x=divmod(index,4)
    tile=atlas[y*96+2:y*96+94,x*96+2:x*96+94].astype(np.float32)
    tile[:,:,:3]*=tile[:,:,3:]/255
    return tile

front=normalized(parts,None,12,True)[0]
side_atlas=load('half-side-transitions')
side_r=sprite_tile(side_atlas,180)
side_l=sprite_tile(side_atlas,181)
standing=world(front,59,102,74,78)
side_right=world(side_r,57,102,78,78)
side_left=world(side_l,57,102,78,78)
# Start with the established 17 standing painting and world placement.
# The separated legs are applied before packing the held 17/25 endpoints.
down_atlas=load('direct-down-body')
down_endpoint_base=(3*(9-1)+9*(3-1))*N
outer_right_stand=world(sprite_tile(down_atlas,down_endpoint_base+8*3+2),56,102,81,78)
outer_right_torso_source=outer_right_stand.copy()
rear_rig=RefinedGroundedLimbs(outer_right_stand)
outer_right_stand=rear_rig.compose(outer_right_stand,0.)
outer_left_stand=outer_right_stand[:,::-1].copy()
# 26/32 are the settled upright upper-neighbour cels, rendered at the same
# width, height, mirroring, and ground baseline as the live renderer.
upper_left_stand=world(normalized(parts,None,9,True,True)[0],62,102,69,78)
upper_right_stand=world(normalized(parts,None,15,True)[0],62,102,69,78)
front_ground=world(read_sprite('ground-front-body.png'),58,128,76,52)
front_between=world(read_sprite('ground-front-inbetween.png'),59,115,74,65)
outer_front=world(read_sprite('ground-outer-front-knees.png'),54,130,84,50)
right_front_middle=world(read_sprite('ground-side-front-mid.png'),63,121,84,59)
left_front_middle=right_front_middle[:,::-1].copy()
right_side_turn=world(read_sprite('ground-side-turn-inbetween.png'),66,118,90,64)
left_side_turn=right_side_turn[:,::-1].copy()
right_forepaw_lift=world(read_sprite('ground-side-forepaw-lift.png'),67,116,93,67)
left_forepaw_lift=right_forepaw_lift[:,::-1].copy()
# The user-selected four-leg reference is the grounded endpoint. Keep its
# proportions; the placement is shared by its mirrored left counterpart.
right_ground=rear_rig.art.copy()
left_ground=right_ground[:,::-1].copy()
right_early=world(read_sprite('ground-lean-early.png'),60,105,82,75)
right_quarter=world(read_sprite('ground-lean-quarter.png'),61,107,85,73)
right_middle=world(read_sprite('ground-lean-middle.png'),62,108,87,72)
right_late=world(read_sprite('ground-lean-late.png'),64,110,91,70)
left_early=right_early[:,::-1].copy()
left_quarter=right_quarter[:,::-1].copy()
left_middle=right_middle[:,::-1].copy()
left_late=right_late[:,::-1].copy()
right_kneel_prep=world(read_sprite('outer-kneel-near-back-prep-rounded-paw.png'),57,102,83,78)
right_kneel_lift=world(read_sprite('outer-kneel-near-back-lift-single-paw.png'),56,104,87,76)
right_kneel_land=world(read_sprite('outer-kneel-near-back-land-single-paw.png'),64,110,91,70)
left_kneel_prep=right_kneel_prep[:,::-1].copy()
left_kneel_lift=right_kneel_lift[:,::-1].copy()
left_kneel_land=right_kneel_land[:,::-1].copy()
step_first,step_second=aligned_sprites(['outer-upright-step-first.png','outer-upright-step-second.png'])
right_step_first=world(step_first,58,102,76,78)
right_step_second=world(step_second,58,102,76,78)
left_step_first=right_step_first[:,::-1].copy()
left_step_second=right_step_second[:,::-1].copy()

def toe(image, left=False):
    # Opposite-side rear toe, independent of the forward forepaws.
    alpha=image[:,:,3]
    start,end=(98,128) if left else (64,94)
    y,x=np.where(alpha[155:188,start:end]>60)
    if not len(y): raise ValueError('Rear toe is missing')
    y=y+155; x=x+start
    bottom=int(y.max())
    bottom_x=x[y>=bottom-3]
    return (int(bottom_x.min()) if left else int(bottom_x.max()),bottom)

def pin_toe(image,target,left=False):
    current=toe(image,left)
    x,y=grid[:,:,0],grid[:,:,1]
    center=target[0]
    radius=np.abs(x-center)
    horizontal=np.clip((22-radius)/6,0,1)
    vertical=np.clip((y-158)/10,0,1)
    weight=horizontal*vertical
    coords=grid.copy()
    coords[:,:,0]+=weight*(current[0]-target[0])
    coords[:,:,1]+=weight*(current[1]-target[1])
    return cv2.remap(image,coords,None,cv2.INTER_LINEAR,borderMode=cv2.BORDER_CONSTANT)

right_anchor=toe(side_right)
left_anchor=toe(side_left,True)
right_ground=pin_toe(right_ground,right_anchor)
left_ground=pin_toe(left_ground,left_anchor,True)
right_early=pin_toe(right_early,right_anchor)
right_quarter=pin_toe(right_quarter,right_anchor)
right_middle=pin_toe(right_middle,right_anchor)
right_late=pin_toe(right_late,right_anchor)
left_early=pin_toe(left_early,left_anchor,True)
left_quarter=pin_toe(left_quarter,left_anchor,True)
left_middle=pin_toe(left_middle,left_anchor,True)
left_late=pin_toe(left_late,left_anchor,True)

def gray(image):
    return (cv2.cvtColor(image[:,:,:3],cv2.COLOR_BGR2GRAY)+32*(1-image[:,:,3]/255)).clip(0,255).astype(np.uint8)

def bell_center(image):
    b,g,r,a=image.transpose(2,0,1)
    mask=(r>155)&(g>100)&(g>b*1.55)&(r>g*1.08)&(a>180)&(grid[:,:,1]<145)
    yy,xx=np.where(mask)
    if not len(xx): raise ValueError('Missing collar landmark')
    return (float(np.median(xx)),float(np.median(yy)))

def keep_rear_contact(frame, planted, left):
    # Replace the registered hind-quarter drawing; planted must be the
    # CURRENT pose, never the unchanged standing leg throughout the action.
    x,y=grid[:,:,0],grid[:,:,1]
    # Cover the full planted rear-foot area, including the partially hidden
    # far paw; clipping the patch between the feet leaves a flat white sliver.
    x0,x1=(69,137) if left else (55,123)
    horizontal=np.clip(np.minimum(x-x0,x1-x)/3,0,1)
    vertical=np.clip((y-152)/10,0,1)
    weight=(horizontal*vertical)[:,:,None]
    return frame*(1-weight)+planted*weight

def morph_contour(first, last, forward, backward, phase, joints=None, soft_endpoints=False):
    """Warp both keys to this instant and interpolate one opaque silhouette.

    Blending their alpha directly produces two translucent paws and collars.
    Signed-distance interpolation instead keeps one solid contour while the
    local colors move between already aligned images.
    """
    warped=[]
    for source_id,(source,flow,distance) in enumerate(((first,forward,phase),(last,backward,1-phase))):
        flow=flow.copy()
        length=np.linalg.norm(flow,axis=2,keepdims=True)
        flow*=np.minimum(1,20/np.maximum(1,length))
        coords=grid.copy()
        for _ in range(4): coords=grid-distance*warp(flow,coords)
        if joints:
            # Register anatomical landmarks before interpolating contours.
            # The paw is translated rigidly; correction fades up the ankle.
            for joint in joints:
                a,b,radii,lift=joint[:4]
                a,b=np.array(a),np.array(b)
                target=np.array(joint[4],dtype=float) if len(joint)>4 else a*(1-phase)+b*phase
                target[1]-=lift*np.sin(np.pi*phase)**2
                origin=(a,b)[source_id]
                rel=grid-target
                radius=np.sqrt(np.sum((rel/np.array(radii))**2,axis=2))
                weight=np.clip((1.65-radius)/0.65,0,1)
                rigid=grid+origin-target
                coords=coords*(1-weight[:,:,None])+rigid*weight[:,:,None]
        warped.append(cv2.remap(source,coords.astype(np.float32),None,cv2.INTER_LINEAR))
    return registered_contour(*warped,phase,soft_endpoints)

def registered_contour(a,b,phase,soft_endpoints):
    def distance(image):
        mask=(image[:,:,3]>100).astype(np.uint8)
        return (cv2.distanceTransform(mask,cv2.DIST_L2,3)
                -cv2.distanceTransform(1-mask,cv2.DIST_L2,3))
    signed=(1-phase)*distance(a)+phase*distance(b)
    alpha=np.clip((signed+0.6)/1.2,0,1)*255
    if soft_endpoints:
        # Keep the original painted edge near each key. A binary silhouette
        # at the final instant otherwise pops back to the softer held cel.
        q=float(np.clip(min(phase,1-phase)/.18,0,1))
        q=q*q*(3-2*q)
        endpoint_alpha=a[:,:,3] if phase<.5 else b[:,:,3]
        alpha=endpoint_alpha*(1-q)+alpha*q
    aa=a[:,:,3:4]/255
    ba=b[:,:,3:4]/255
    ca=a[:,:,:3]/np.maximum(aa,0.001)
    cb=b[:,:,:3]/np.maximum(ba,0.001)
    # Both paintings are registered to the same contour. Carry fur and
    # ink through the whole interval instead of switching in a single cel.
    weight=phase*phase*(3-2*phase)
    wa=(1-weight)*aa; wb=weight*ba
    color=(ca*wa+cb*wb)/np.maximum(wa+wb,0.001)
    result=np.empty_like(a)
    result[:,:,3]=alpha
    result[:,:,:3]=color*(alpha[:,:,None]/255)
    return result

def put(index,image):
    image=image.copy()
    image[:,:,:3]*=255/np.maximum(1,image[:,:,3:])
    image=cv2.resize(image.clip(0,255),(SIDE,SIDE),interpolation=cv2.INTER_AREA).round().astype(np.uint8)
    row,col=divmod(index,4)
    sheet[row*SIDE:(row+1)*SIDE,col*SIDE:(col+1)*SIDE]=image

def load_sheet_panels_with_boxes(name):
    """Cut a 3x2 white-background key sheet into transparent premultiplied panels."""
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
            panel=np.dstack([crop,mask*255.]).astype(np.float32)
            panels.append((panel,(int(xs.min()),int(ys.min()),int(xs.max()+1),int(ys.max()+1))))
    return panels

def place_legless(panel,panel_box,reference_box,rect):
    """Place a legless torso using the original sheet's body transform so the
    edited body keeps the same scale and position as the reference pose."""
    lx0,ly0,lx1,ly1=panel_box
    ox0,oy0,ox1,oy1=reference_box
    rx0,ry0,rx1,ry1=rect
    sx=(rx1-rx0)/(ox1-ox0); sy=(ry1-ry0)/(oy1-oy0)
    height,width=panel.shape[:2]
    scaled_w=max(1,int(round(width*sx))); scaled_h=max(1,int(round(height*sy)))
    tile=cv2.resize(panel,(scaled_w,scaled_h),interpolation=cv2.INTER_AREA)
    out=np.zeros((SIDE,SIDE,4),np.float32)
    left=int(round(rx0+(lx0-ox0)*sx)); top=int(round(ry0+(ly0-oy0)*sy))
    xa=max(0,left); ya=max(0,top)
    xb=min(SIDE,left+scaled_w); yb=min(SIDE,top+scaled_h)
    if xa<xb and ya<yb:
        out[ya:yb,xa:xb]=tile[ya-top:yb-top,xa-left:xb-left]
    return out

def chest_key(side,rect):
    """The fourth edited panel has a complete chest with neither foreleg."""
    name='ground-'+side
    index=3
    panel,box=load_sheet_panels_with_boxes(name+'-legless')[index]
    _,reference=load_sheet_panels_with_boxes(name+'-sheet')[index]
    chest=place_legless(panel,box,reference,rect)
    coords=grid.copy()
    x,y=grid.transpose(2,0,1)
    coords[:,:,0]-=3*np.clip((94-x)/20,0,1)*np.clip((y-120)/15,0,1)
    coords[:,:,1]+=np.clip((120-x)/22,0,1)*np.clip((y-132)/32,0,1)*(13 if side=='full' else 9)
    return cv2.remap(chest,coords,None,cv2.INTER_LINEAR)

def limb_mask(points):
    mask=np.zeros((SIDE,SIDE),np.uint8)
    cv2.fillPoly(mask,[np.array(points,np.int32)],255,cv2.LINE_AA)
    return mask.astype(np.float32)[:,:,None]/255

def lower_body(start,chest,end,full):
    """Separate the standing arm before tilting the chest. Warp each painted
    arm in its own shoulder frame, so chest fur never replaces the moving paw."""
    from rear_leg_rig import ease
    x,y=grid.transpose(2,0,1)
    if full:
        outline=[(84,122),(88,114),(100,116),(106,121),(113,130),(116,141),
                 (111,148),(101,150),(92,143),(85,133)]
        shoulder=(95,121)
        toe=(105,141)
    else:
        outline=[(76,124),(81,115),(92,116),(98,121),(109,131),(108,140),
                 (102,144),(91,143),(82,137),(77,132)]
        shoulder=(87,121)
        toe=(99,135)
    mask=limb_mask(outline)
    # Feather only at the shoulder socket, never through the paw.
    folded=start*mask*np.clip((y-shoulder[1]+6)/8,0,1)[:,:,None]
    clean=start.copy()
    clean[:,:,:3]=cv2.inpaint(np.clip(start[:,:,:3],0,255).astype(np.uint8),
                              (mask[:,:,0]>.05).astype(np.uint8),4,cv2.INPAINT_NS)
    # The smaller arm belongs behind the chest. Its visible area is determined
    # by the chest edge while the shoulder turns into view.
    far_mask=limb_mask([(125,118),(138,124),(138,141),(127,141),(122,137)])
    if not full:
        clean*=1-far_mask*np.clip((x-122)/3,0,1)[:,:,None]
    planted=limb_mask([(118,158),(128,147),(141,150),(145,155),(143,164),
                       (142,171),(147,178),(149,185),(123,185),(119,165)])
    near=end*planted*np.clip((y-149)/9,0,1)[:,:,None]
    far=end*limb_mask([(140,168),(150,164),(164,167),(166,181),(148,181),(141,174)])
    # Continue the far wrist underneath the bib while the paw is airborne.
    for row in range(154,169):
        far[row,144:151]=far[170,144:151]
    rest_far=start*far_mask if not full else far
    loaded=end.copy()
    loaded*=np.clip((168-y)/6,0,1)[:,:,None]
    # Keep one full chest behind the turning arm until the final compression.
    def flows(a,b):
        return [cv2.GaussianBlur(solver.calc(gray(i),gray(j),None),(0,0),4)
                for i,j in ((a,b),(b,a))]
    paths=[(clean,chest),(chest,loaded)]
    motion=[flows(*pair) for pair in paths]
    def collar(body):
        b,g,r,a=body.transpose(2,0,1)
        ink=(r>145)&(g<.75*r)&(b<g)&(a>200)
        rows,cols=np.where(ink)
        knot=cols<np.percentile(cols,24)
        return (float(np.median(cols[knot])),float(np.median(rows[knot])))
    knots=[collar(k) for k in [clean,chest,loaded]]
    def pose(art,base,tip,root,paw,width=1.):
        axis=np.subtract(paw,root)
        orig=np.subtract(tip,base)
        length=np.linalg.norm(axis)
        tangent=axis/length
        normal=np.array([tangent[1],-tangent[0]])
        across=np.array([orig[1],-orig[0]])/np.linalg.norm(orig)
        inv=np.outer(orig/length,tangent)+np.outer(across/width,normal)
        coords=(grid-root)@inv.T+base
        return cv2.remap(art,coords.astype(np.float32),None,cv2.INTER_LINEAR)
    def at(t):
        lean=ease(t/.83)
        fall=ease((t-.41)/.49)
        settle=ease((t-.71)/.25)
        u=lean*.76+.24*settle
        stage=int(u>.70)
        q=(u-.70)/.30 if stage else u/.70
        a,b=paths[stage]
        body=morph_contour(a,b,*motion[stage],q,
            joints=[(knots[stage],knots[stage+1],(11.,8.),0.),
                    (bell_center(a),bell_center(b),(11.,9.),0.)],soft_endpoints=True)
        root=np.array(shoulder)*(1-u)+np.array([133.,153.])*u
        # The shoulder carries the tucked paw forward first. The paw swings
        # below the elbow only after the chest has travelled forward.
        paw=root+np.subtract(toe,shoulder)*(1-fall)+np.array([5.,24.])*fall
        paw[0]+=2*np.sin(np.pi*fall)
        raised=pose(folded,shoulder,toe,root,paw,1+.09*fall)
        down=pose(near,(133,153),(138,177),root,paw,1+.08*(1-settle))
        arm=registered_contour(raised,down,ease((t-.53)/.30),True)
        far_tip=np.array([129.,133.] if not full else [121.,135.])*(1-u)+np.array([154.,175.])*u
        far_tip[0]+=1.5*np.sin(np.pi*u)
        far_tip[1]-=2*np.sin(np.pi*u)
        # Pivot the distant wrist towards the breast, keeping its upper
        # attachment hidden behind the bib even at maximum reach.
        other=pose(far,(154,175),(154,185),far_tip,far_tip+[3*(1-settle),10])
        if not full:
            tucked=pose(rest_far,(129,133),(129,143),far_tip,far_tip+[0,10])
            other=registered_contour(tucked,other,fall,True)
        result=over(over(other,body),arm)
        # Once the paw is loaded its painting coincides with the held cel.
        # Restore the subpixel edges lost during layer separation.
        if t>.84:
            return registered_contour(result,end,ease((t-.84)/.16),True)
        if t<.14:
            return registered_contour(start,result,ease(t/.14),True)
        return result
    return at

def interpolated_rects(start,end,count=6):
    return np.linspace(start,end,count)

def plant_paw(frame, source, center, radius=14):
    """Keep a complete painted paw rigid; blend only above the ankle."""
    x,y=grid[:,:,0],grid[:,:,1]
    weight=np.clip((radius-np.abs(x-center))/3,0,1)*np.clip((y-163)/7,0,1)
    return frame*(1-weight[:,:,None])+source*weight[:,:,None]

def replace_lower_paw(frame, source, x0, x1):
    """Replace its old footprint too, not just paint at the destination."""
    x,y=grid[:,:,0],grid[:,:,1]
    weight=np.clip(np.minimum(x-x0,x1-x)/3,0,1)*np.clip((y-163)/7,0,1)
    return frame*(1-weight[:,:,None])+source*weight[:,:,None]

def left_near_contact(frame,amount=2.):
    # Half-side left artwork has a two-world-unit asymmetric toe calibration.
    # Keep the approved (103,179) contact instead of blindly mirroring the
    # right toe to (101,179). The fixed far support at x=81 stays untouched.
    x,y=grid[:,:,0],grid[:,:,1]
    weight=np.clip(np.minimum(x-99,136-x)/2,0,1)*np.clip((y-155)/15,0,1)
    coords=grid.copy(); coords[:,:,0]-=weight*amount
    return cv2.remap(frame,coords,None,cv2.INTER_LINEAR,borderMode=cv2.BORDER_CONSTANT)

# Use the same planted foot at the endpoint as in the adjoining frames, so
# arriving at the held pose does not replace the paw in a single frame.
# The redrawn complete limbs replace the old standing-foot patch. The
# independent support layer owns the planted foot and its occlusion.
right_ground_torso_source=right_ground.copy()
left_ground_torso_source=left_ground.copy()
right_ground=rear_rig.compose(right_ground,1.)
left_ground=rear_rig.compose(left_ground[:,::-1],1.)[:,::-1].copy()
left_ground=left_near_contact(left_ground)
# Hard body cut for the generated key drawings: keep everything above the
# belly floor line and keep everything to the right of the pose's leg gap.
# The gap moves left in crouched panels so the generated forelegs stay
# complete; only the generated hind-leg area is opened for the rig layers.
floor_profile=np.interp(grid[0,:,0],[48,60,72,92,125],[144,151,159,164,161])[None,:]
def hard_body_keep(cut):
    below=grid[:,:,1]>floor_profile
    return (~(below&(grid[:,:,0]<cut))).astype(np.float32)
def over(back,front):
    return front+back*(1-front[:,:,3:4]/255.)
edges=[(standing,front_ground),(side_right,right_ground),(right_ground,front_ground),
       (front_ground,left_ground),(side_left,left_ground)]
for edge,(start,end) in enumerate(edges):
    if edge in (1,4):
        # Rebuilt below from the generated single-source key sheet.
        continue
    if edge==0:
        pairs=[(start,front_between),(front_between,end)]
    elif edge==2:
        pairs=[(start,right_front_middle),(right_front_middle,end)]
    else:
        pairs=[(start,left_front_middle),(left_front_middle,end)]
    pair_flows=[]
    for first,last in pairs:
        flows=[solver.calc(gray(first),gray(last),None),solver.calc(gray(last),gray(first),None)]
        pair_flows.append([cv2.GaussianBlur(flow,(0,0),4) for flow in flows])
    for k in range(1,N+1):
        t=k/(N+1)
        progress=t*t*(3-2*t)*2
        stage=min(int(progress),1); phase=progress-stage
        first,last=pairs[stage]
        joints=[]
        if edge==0 and stage==0:
            # The cream forepaws travel over a similarly coloured chest.
            # Optical flow alone follows the chest and leaves two sets of toes.
            for sign in (-1,1):
                # Release the constraint before the toes overlap the planted
                # rear feet, otherwise the rigid patch lifts the ground line.
                joints.append(((96+sign*21,134.),(96+sign*13,151.),(9.,8.),0.))
        frame=morph_contour(first,last,*pair_flows[stage],phase,
                            joints=joints,soft_endpoints=True)
        put(edge*N+k-1,frame)
# 02<->03 and 08<->07: legless generated torso keys already reserve the
# hind-leg area; the old planted-leg morph supplies the hind legs and toe
# contacts underneath the natural torso silhouette. Stop the contact layer
# at x=124 so its old chest/scarf/bell silhouette cannot peek out beside the
# legless torso as stray slivers.
half_rects=interpolated_rects((57.,102.,135.,180.),(62.,115.,164.,183.))
half_chest=chest_key('half',half_rects[3])
half_keep=hard_body_keep(122.)[:,:,None]
half_lower=lower_body(side_right*half_keep,half_chest,
                      rear_rig.torso(right_ground_torso_source),False)
half_contact=[solver.calc(gray(side_right),gray(right_ground),None),
              solver.calc(gray(right_ground),gray(side_right),None)]
half_contact=[cv2.GaussianBlur(flow,(0,0),4) for flow in half_contact]
contact_region=((grid[:,:,1]>=134)&(grid[:,:,0]>=35)&(grid[:,:,0]<=124)).astype(np.float32)[:,:,None]  # hind legs only; front chest excluded
for k in range(1,N+1):
    t=(k-1)/(N-1); u=t*t*(3-2*t)
    body=half_lower(t)
    near=(80.,175.); far=(111.,175.)
    contact=morph_contour(side_right,right_ground,half_contact[0],half_contact[1],u,
        joints=[(near,near,(12.,8.),0.),(far,far,(10.,8.),0.)],
        soft_endpoints=True)
    # The far paw stays planted. Isolate it before compositing, so the
    # descending front leg cannot leave a cropped copy beside the rear toe.
    fixed=registered_contour(side_right,rear_rig.support,u,True)
    band=np.clip((grid[:,:,0]-92)/7,0,1)*np.clip((grid[:,:,1]-151)/12,0,1)
    contact=contact*(1-band[:,:,None])+fixed*band[:,:,None]
    frame=body+contact*contact_region*(1-body[:,:,3:4]/255.)
    if k==1: frame=side_right.copy()
    elif k==N: frame=right_ground.copy()
    put(1*N+k-1,frame)
    left_frame=frame[:,::-1].copy()
    if k==1: left_frame=side_left.copy()
    elif k==N: left_frame=left_ground.copy()
    else:
        left_frame=left_near_contact(left_frame,2.*u)
        # The authored left stance has its own toe calibration.
        if t<.18:
            left_frame=registered_contour(side_left,left_frame,t/.18,True)
    put(4*N+k-1,left_frame)
for i,frame in enumerate((right_ground,front_ground,left_ground)):
    put(5*N+i,frame)
# Additional strips: front 05 -> 21, right 20 -> 21, and 21 -> left 22.
# Existing 03–07 strip and endpoint indices are intentionally unchanged.
for edge,(start,end) in enumerate(((front_ground,outer_front),
                                   (right_front_middle,outer_front),
                                   (outer_front,left_front_middle))):
    flows=[solver.calc(gray(start),gray(end),None),solver.calc(gray(end),gray(start),None)]
    flows=[cv2.GaussianBlur(flow,(0,0),4) for flow in flows]
    for k in range(1,N+1):
        t=k/(N+1)
        t=t*t*(3-2*t)
        put(5*N+3+edge*N+k-1,morph_contour(start,end,*flows,t,soft_endpoints=True))
put(8*N+3,outer_front)
# Dedicated 30-frame strips for the two adjacent side-to-front arcs.
def held_tile(index):
    row,col=divmod(index,4)
    return sheet[row*SIDE:(row+1)*SIDE,col*SIDE:(col+1)*SIDE].copy()

def held_world(index):
    image=held_tile(index).astype(np.float32)
    image[:,:,:3]*=image[:,:,3:]/255
    return image

# Match the ACTUAL held 03/04/06/07 cels, including the legacy midpoint's
# precise sampling. Turn the torso through most of the timeline; lifting
# and landing the paw must not consume most of the angular change's frames.
for edge,(start_id,end_id) in enumerate(((5*N,2*N+15),(3*N+15,5*N+2))):
    keys=(held_world(start_id),right_forepaw_lift,right_side_turn,held_world(end_id)) if edge==0 else \
         (held_world(start_id),left_side_turn,left_forepaw_lift,held_world(end_id))
    pairs=list(zip(keys,keys[1:]))
    flows=[]
    for first,last in pairs:
        pair=[solver.calc(gray(first),gray(last),None),solver.calc(gray(last),gray(first),None)]
        flows.append([cv2.GaussianBlur(flow,(0,0),4) for flow in pair])
    def arc_frame(stage,phase):
        # Shoulder stays attached; the outer paw follows an explicit small
        # lifted arc rather than changing position at the texture swap.
        shoulders=[(137.,144.),(135.,143.),(128.,145.),(119.,146.)]
        paws=[(143.,178.),(137.,171.),(130.,177.),(119.,176.)]
        if edge==1:
            shoulders=[(191-x,y) for x,y in shoulders[::-1]]
            paws=[(191-x,y) for x,y in paws[::-1]]
        joints=[(shoulders[stage],shoulders[stage+1],(10.,10.),0.),
                (paws[stage],paws[stage+1],(7.,6.),1.5),
                (bell_center(pairs[stage][0]),bell_center(pairs[stage][1]),(12.,10.),0.)]
        return morph_contour(*pairs[stage],*flows[stage],phase,joints=joints,soft_endpoints=True)

    # Parameterize by visible motion, not by reference-image count. Each
    # large body turn receives more cels; small lift/settle movements receive
    # fewer. Sampling a dense path first prevents one key pair consuming
    # only a few frames and popping into the final side pose.
    positions=[0.]; distances=[0.]
    previous=cv2.GaussianBlur(keys[0],(0,0),1.)
    for stage in range(len(pairs)):
        for sample in range(1,41):
            phase=sample/40
            current=cv2.GaussianBlur(arc_frame(stage,phase),(0,0),1.)
            diff=np.abs(current-previous)
            distances.append(distances[-1]+float(diff[:,:,:3].sum()+2*diff[:,:,3].sum()))
            positions.append(stage+phase)
            previous=current
    for k in range(1,N+1):
        t=(k-1)/(N-1)
        position=float(np.interp(t*t*(3-2*t)*distances[-1],distances,positions))
        stage=min(int(position),len(pairs)-1); phase=position-stage
        index=8*N+4+edge*N+k-1
        put(index,arc_frame(stage,phase))
        if k in (1,N):
            row,col=divmod(index,4)
            sheet[row*SIDE:(row+1)*SIDE,col*SIDE:(col+1)*SIDE]=held_tile(start_id if k==1 else end_id)
# Two direct outer-neighbour strips. The same cel sequence runs backward on
# return; it never routes through middle-ring 01/02 or 09/08.
# Generated single-source torso keys keep the scarf/forelegs coherent; the
# existing rear rig supplies the fixed support leg and the bone-driven near leg.
outer_rects=interpolated_rects((56.,102.,137.,180.),(62.,115.,164.,183.))
outer_chest=chest_key('full',outer_rects[3])
outer_support_guard=(~((grid[:,:,0]>=106)&(grid[:,:,0]<=121)&(grid[:,:,1]>=170)&(grid[:,:,1]<=182))).astype(np.float32)[:,:,None]
outer_lower=lower_body(rear_rig.torso(outer_right_torso_source),outer_chest,
                       rear_rig.torso(right_ground_torso_source),True)
for edge,end in enumerate((right_ground_torso_source,left_ground_torso_source[:,::-1])):
    for k in range(1,N+1):
        t=(k-1)/(N-1)
        frame=outer_lower(t)*outer_support_guard
        # Explicit stacking: fixed far support leg, then the bone-driven near
        # hind leg, with the legless torso and its complete forelegs on top.
        legs=over(rear_rig.support,rear_rig.near_at(t))
        frame=over(legs,frame)
        if k==1: frame=outer_right_stand.copy()
        elif k==N: frame=rear_rig.compose(end,1.)
        if edge==1:
            frame=frame[:,::-1].copy()
            frame=left_near_contact(frame,2.*t*t*(3-2*t))
        put(10*N+4+edge*N+k-1,frame)
# Direct outer upper-neighbour standing turns, 26 -> 25 and 32 -> 17.
for edge in range(2):
    # Normalize to face right while authoring the contacts, then mirror back.
    # First the far paw takes a step while the near paw supports. Only after
    # the far paw lands does the near paw lift; they do not slide together.
    start=upper_left_stand[:,::-1].copy() if edge==0 else upper_right_stand
    end=outer_left_stand[:,::-1].copy() if edge==0 else outer_right_stand
    first=replace_lower_paw(right_step_first,start,66.,107.)
    landed=replace_lower_paw(first,end,101.,126.)
    second=replace_lower_paw(right_step_second,end,98.,126.)
    keys=[start,first,landed,second,end]
    near=[(93.,174.),(93.,174.),(93.,174.),(77.,168.),(88.,175.)]
    far=[(110.,171.),(116.,168.),(111.,175.),(111.,175.),(111.,175.)]
    pairs=list(zip(keys,keys[1:])); flows=[]
    for first,last in pairs:
        pair=[solver.calc(gray(first),gray(last),None),solver.calc(gray(last),gray(first),None)]
        flows.append([cv2.GaussianBlur(flow,(0,0),4) for flow in pair])
    for k in range(1,N+1):
        t=k/(N+1); q=t*t*(3-2*t)*len(pairs)
        stage=min(int(q),len(pairs)-1); phase=q-stage
        frame=morph_contour(*pairs[stage],*flows[stage],phase,
            joints=[(near[stage],near[stage+1],(11.,7.),0.),
                    (far[stage],far[stage+1],(8.,7.),0.),
                    (bell_center(pairs[stage][0]),bell_center(pairs[stage][1]),(12.,10.),0.)])
        frame=plant_paw(frame,start,93.) if stage<2 else plant_paw(frame,end,111.,12)
        if edge==0: frame=frame[:,::-1].copy()
        put(12*N+4+edge*N+k-1,frame)
# Held 17/25 use the same world canvas and sampling as their transition cels.
# Drawing them through the old independently scaled viewport moves the foot
# by a fraction of a screen pixel even with identical underlying artwork.
put(14*N+4,outer_right_stand)
put(14*N+5,outer_left_stand)
assert cv2.imwrite(str(ASSETS/'grounded-middle-transitions.png'),sheet)
print('rear anchors:',right_anchor,left_anchor,'ground endpoints:',toe(right_ground),toe(left_ground,True))
