"""Physical/occlusion regressions for the separate rear-leg animation layers."""
import unittest
import cv2
import numpy as np
from paths import ASSETS
from rear_leg_rig import RearLegRig,standing_world
from refined_grounded_limbs import RefinedGroundedLimbs


class RearLegChecks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        atlas=cv2.imread(str(ASSETS/'direct-down-body.png'),-1)
        cls.standing=standing_world(atlas)
        cls.rig=RearLegRig(cls.standing)

    def test_fixed_hip_and_rigid_bone_lengths(self):
        r=self.rig
        rest1=np.linalg.norm(np.array(r.knee)-r.hip)
        rest2=np.linalg.norm(np.array(r.ankle)-r.knee)
        for t in np.linspace(0,1,61):
            hip,knee,ankle=r.joints(t)
            np.testing.assert_array_equal(hip,r.hip)
            self.assertAlmostEqual(np.linalg.norm(knee-hip),rest1,places=5)
            self.assertAlmostEqual(np.linalg.norm(ankle-knee),rest2,places=5)
            thigh,shin,paw=r.matrices(t)
            np.testing.assert_allclose(thigh@[*r.hip,1],r.hip,atol=1e-4)
            np.testing.assert_allclose(shin@[*r.ankle,1],ankle,atol=1e-4)
            for matrix in (thigh,shin,paw):
                np.testing.assert_allclose(matrix[:,:2].T@matrix[:,:2],np.eye(2),atol=1e-6)

    def test_paw_keeps_its_painted_area_instead_of_retracting(self):
        r=self.rig
        reference=r.near[171:180,72:105,3]
        for t in np.linspace(0,1,61):
            frame=r.near_at(t)
            inverse=cv2.invertAffineTransform(r.matrices(t)[2])
            aligned=cv2.warpAffine(frame,inverse,(192,192),flags=cv2.INTER_LINEAR)
            area=aligned[171:180,72:105,3].sum()/reference.sum()
            self.assertGreater(area,.95,f'paw collapsed at {t}: {area}')
            self.assertLess(area,1.05,f'paw enlarged at {t}: {area}')

    def test_support_is_revealed_by_occlusion_only(self):
        r=self.rig
        fixed=r.support.copy()
        torso=r.torso(self.standing)
        foot=np.s_[168:181,94:124]
        visible=[]
        for t in np.linspace(0,.52,61):
            near=r.near_at(t)
            alpha=r.support[:,:,3]/255*(1-torso[:,:,3]/255)*(1-near[:,:,3]/255)
            visible.append(float(alpha[foot].sum()))
            combined=r.compose_clean(torso,t)
            exposed=(near[:,:,3]==0)&(torso[:,:,3]==0)&(fixed[:,:,3]>0)
            np.testing.assert_array_equal(combined[exposed],fixed[exposed])
            np.testing.assert_array_equal(r.support,fixed)
        # The unified slimmer standing hind leg covers less of the far foot
        # at rest, so the reveal margin is smaller than with the old wide art.
        self.assertGreater(visible[-1],visible[0]*1.08)
        self.assertGreaterEqual(min(np.diff(visible)),-.5,'support visibility is not coordinated with leg lift')

    def test_old_painted_feet_are_absent_from_torso_layer(self):
        self.assertEqual(float(self.rig.torso(self.standing)[170:185,48:124,3].max()),0.)


class RefinedLimbChecks(RearLegChecks):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        cls.rig=RefinedGroundedLimbs(cls.standing)

    def test_support_is_revealed_by_occlusion_only(self):
        r=self.rig
        fixed=r.support.copy()
        visible=[]
        for t in np.linspace(0,.52,61):
            near=r.near_at(t)
            combined=r.compose_clean(np.zeros_like(fixed),t)
            exposed=(near[:,:,3]==0)&(fixed[:,:,3]>0)
            np.testing.assert_array_equal(combined[exposed],fixed[exposed])
            np.testing.assert_array_equal(r.support,fixed)
            # Check the planted foot, not the thigh: a bending knee can
            # legitimately change occlusion over the upper leg separately.
            visible.append(float((fixed[:,:,3]/255*(1-near[:,:,3]/255))[168:181,94:124].sum()))
        self.assertGreater(visible[-1]-visible[0],2.,'near leg failed to uncover the far leg')
        self.assertGreaterEqual(min(np.diff(visible)),-.1)

    def test_paw_keeps_its_painted_area_instead_of_retracting(self):
        # The refined rig folds the standing leg into the redrawn compact leg,
        # so the paw shape changes by design. It must stay a solid paw through
        # the fold and land on the authored compact foot, not the wide standing
        # paw pulled backwards off the paint.
        r=self.rig
        areas=[int((r.near_at(t)[:,:,3]>200).sum()) for t in np.linspace(0,1,61)]
        self.assertGreater(min(areas),250)
        self.assertLess(max(b-a for a,b in zip(areas,areas[1:])),80)
        endpoint=r.near_at(1.)
        np.testing.assert_array_equal(endpoint,r.drawing.near_at(1.))
        yy,xx=np.where(endpoint[:,:,3]>60)
        bottom=xx[yy>=yy.max()-3]
        self.assertLessEqual(int(bottom.max()-bottom.min()+1),23)
        self.assertGreaterEqual(int(bottom.min()),68)

    def test_near_and_far_hind_leg_proportions_stay_balanced(self):
        # The near foot must not shrink into a thin sliver, and the static far
        # support leg must keep its slimmed width instead of returning to the
        # heavier standing column.
        near=self.rig.drawing.near_at(1.)[:,:,3]
        far=self.rig.support[:,:,3]
        def span(alpha,y):
            xs=np.where(alpha[y]>60)[0]
            return int(xs.max()-xs.min()+1) if len(xs) else 0
        near_foot=[span(near,y) for y in range(172,179)]
        far_leg=[span(far,y) for y in range(158,171)]
        far_paw=[span(far,y) for y in range(174,179)]
        standing_foot=[span(self.rig.near_at(0.)[:,:,3],y) for y in range(172,177)]
        def right(alpha,y):
            xs=np.where(alpha[y]>60)[0]
            return int(xs.max()) if len(xs) else 0
        leg_front=max(right(far,y) for y in range(160,168))
        paw_front=max(right(far,y) for y in range(172,179))
        self.assertGreaterEqual(min(near_foot),19)
        # Compare the paw to the ankle, not the newly rounded upper calf.
        self.assertTrue(23<=max(far_leg)<=26)
        ankle=[span(far,y) for y in range(166,171)]
        self.assertLessEqual(max(ankle),22)
        self.assertGreater(max(far_paw),max(ankle),'far paw must be wider than its leg')
        self.assertLessEqual(max(far_paw),26)
        self.assertGreaterEqual(paw_front-leg_front,3,'far paw must extend forward')
        for y in range(172,180):
            xs=np.where(far[y]>60)[0]
            if not len(xs): continue
            b,g,r,a=self.rig.support[y,int(xs.min())]
            lum=(0.114*b+0.587*g+0.299*r)*255/max(a,1.)
            self.assertLess(lum,120,f'light near-paw residue at far heel row {y}')
        self.assertGreaterEqual(min(standing_foot),21)
        self.assertLessEqual(max(standing_foot),26)

    def test_tucked_forepaw_keeps_its_outline_through_forward_lean(self):
        # Inspect the actual baked paw. Whole-frame deltas miss a cream paw
        # vanishing into a cream chest. Sample the same wrist in both mirrors.
        atlas=cv2.imread(str(ASSETS/'grounded-middle-transitions.png'),-1)
        for base,centres in [(30,[(110,143),(116,147),(123,153),(128,159),(129,165)]),
                             (304,[(114,149),(119,153),(125,158),(129,163),(131,167)])]:
            for mirror in (False,True):
                offset=(90 if base==30 else 30) if mirror else 0
                for k,(x,y) in zip((9,12,15,18,21),centres):
                    index=base+offset+k
                    row,col=divmod(index,4)
                    tile=atlas[row*192:(row+1)*192,col*192:(col+1)*192]
                    if mirror: tile=tile[:,::-1]
                    patch=tile[y-8:y+10,x-10:x+10]
                    opaque=patch[:,:,3]>200
                    self.assertGreater(np.count_nonzero(opaque&(patch[:,:,2]<122)),28,index)
                    self.assertGreater(np.count_nonzero(opaque&(patch[:,:,2]>210)),65,index)

    def test_grounded_forelegs_stay_full_and_stout(self):
        alpha=self.rig.torso(self.rig.art)[:,:,3]
        def span(y,xlo,xhi):
            xs=np.where(alpha[y,xlo:xhi]>200)[0]
            return int(xs.max()-xs.min()+1) if len(xs) else 0
        self.assertGreater(float(alpha[170,126]),200.,
                           'near foreleg outline is still feathered by the old rear-leg mask')
        self.assertGreaterEqual(span(171,120,140),16,'near foreleg is too thin')
        self.assertGreaterEqual(span(171,141,162),17,'far foreleg is too thin')
        self.assertGreaterEqual(span(176,136,162),19,'far forepaw is too narrow')

    def test_rest_and_grounded_near_toes_keep_the_authored_ground_line(self):
        for t in (0.,1.):
            alpha=self.rig.near_at(t)[:,:,3]
            yy,xx=np.where(alpha>60)
            self.assertEqual(int(yy.max()),179)
            if t==1.:
                self.assertEqual(int(xx[yy>=yy.max()-3].max()),90)


if __name__=='__main__':
    unittest.main()
