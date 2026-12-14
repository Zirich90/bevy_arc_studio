"""Clean-room, static Epsilon Archer model from the official portrait and sprite."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import struct
import sys

import bpy
from mathutils import Matrix, Vector
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_initiate import limb, materials, oval, panel, run
from build_lasher import MeshBuilder, box, empty, loft, output_path, rod

SEED = 424309
REFERENCE = "https://mentalomega.com/index.php?page=epsilon_infantry"
CLOTH, PLATE, CAST, AMBER, VIOLET, OPTIC, RUBBER, GRIP = range(8)
PALETTE = (
    ("Blue-charcoal undersuit", (.126,.157,.174), .88, 0),
    ("Slate polymer armor", (.278,.343,.375), .52, .24),
    ("Dark anodized trim", (.261,.303,.323), .37, .59),
    ("Amber projective light", (1.0,.37,.062), .30, .07),
    ("Epsilon purple enamel", (.383,.207,.477), .50, .20),
    ("Blue optic glass", (.153,.61,.83), .22, .13),
    ("Graphite sole and seals", (.077,.086,.095), .86, 0),
    ("Black gauntlet fabric", (.154,.172,.193), .69, .05),
)


def body(m):
    oval(m, [
        (.94,0,-.025,.184,.121),(1.03,0,-.023,.194,.126),
        (1.12,0,-.025,.170,.120),(1.22,0,-.028,.200,.132),
        (1.39,0,-.036,.244,.151),(1.51,0,-.031,.275,.136),
        (1.595,0,-.025,.217,.115),(1.638,0,-.015,.110,.091),
    ], CLOTH, 32)
    oval(m, [(1.49,0,-.012,.132,.111),(1.55,0,.004,.118,.103),
             (1.624,0,.012,.091,.084),(1.683,0,.019,.094,.089)], GRIP)
    for side in (-1,1):
        def P(points):
            return [(side*x,y,z) for x,y,z in points]
        panel(m,P([(.018,.108,1.224),(.127,.101,1.236),(.189,.071,1.290),
                   (.228,.067,1.458),(.189,.069,1.530),(.102,.107,1.545),
                   (.013,.129,1.484)]),.048,PLATE,.012)
        panel(m,P([(.016,.145,1.353),(.123,.138,1.378),(.201,.091,1.431),
                   (.202,.089,1.464),(.123,.137,1.423),(.016,.145,1.394)]),.019,CAST,.004)
        for z in (1.135,1.177):
            box(m,(side*.128,.082,z),(.115,.087,.031),CAST,.009,
                Matrix.Rotation(side*.21,3,"Z"))
        box(m,(side*.140,-.041,1.061),(.110,.145,.111),GRIP,.016)
        box(m,(side*.148,.026,1.082),(.091,.028,.044),VIOLET,.005)
        run(m,P([(.100,.102,1.577),(.096,.026,1.618),(.100,-.058,1.602),
                 (.133,-.135,1.535)]),.016,RUBBER)
    oval(m,[(1.016,0,-.020,.198,.132),(1.038,0,-.020,.201,.134),
            (1.086,0,-.025,.197,.131)],RUBBER)
    box(m,(0,.116,1.052),(.083,.045,.062),CAST,.009)
    box(m,(0,.142,1.051),(.035,.013,.027),VIOLET,.004)
    box(m,(0,-.150,1.374),(.288,.158,.296),GRIP,.031)
    box(m,(0,-.232,1.385),(.226,.054,.248),PLATE,.019)
    for z in (1.311,1.348,1.385,1.422):
        box(m,(0,-.267,z),(.152,.017,.010),RUBBER,.003)


def helmet(m):
    oval(m, [
        (1.611,0,.008,.065,.065),(1.646,0,.010,.082,.086),
        (1.704,0,.014,.105,.099),(1.752,0,.008,.104,.110),
        (1.792,0,-.000,.109,.113),(1.840,0,-.016,.103,.112),
        (1.886,0,-.023,.076,.094),(1.920,0,-.020,.043,.056),
        (1.928,0,-.017,.020,.028),
    ], PLATE, 32)
    panel(m,[(-.071,.075,1.672),(-.107,.072,1.743),(-.100,.072,1.785),
             (-.056,.112,1.811),(0,.125,1.807),(.056,.112,1.811),
             (.100,.072,1.785),(.107,.072,1.743),(.071,.075,1.672),
             (.028,.111,1.638),(-.028,.111,1.638)],.032,RUBBER,.008)
    for side in (-1,1):
        def P(points):
            return [(side*x,y,z) for x,y,z in points]
        panel(m,P([(.010,.129,1.742),(.069,.108,1.742),(.097,.087,1.770),
                   (.080,.103,1.786),(.018,.130,1.782)]),.014,CAST,.006)
        panel(m,P([(.020,.136,1.753),(.065,.117,1.751),(.080,.104,1.766),
                   (.071,.115,1.774),(.027,.137,1.772)]),.006,OPTIC,.002)
        panel(m,P([(.013,.127,1.642),(.058,.109,1.654),(.092,.090,1.710),
                   (.055,.109,1.726),(.011,.140,1.693)]),.015,PLATE,.006)
        box(m,(side*.106,-.027,1.756),(.035,.060,.056),CAST,.008)
        run(m,P([(.116,-.044,1.740),(.107,-.061,1.694),(.085,-.087,1.665)]),.009,GRIP)
        for z in (1.660,1.676,1.692):
            box(m,(side*.025,.134,z),(.024,.015,.006),CAST,.002,segments=1)
    box(m,(0,.124,1.824),(.109,.025,.030),CAST,.009)


def fist(m, xyz, axis, side):
    p, v = Vector(xyz), Vector(axis).normalized()
    cross = Vector((1,0,0)).cross(v).normalized()
    across = v.cross(cross).normalized()
    limb(m,[(p-v*.039,.051,.040),(p,.055,.046),(p+v*.040,.051,.041)],GRIP,16)
    for j in range(4):
        k=p+across*((j-1.5)*.023)+v*.030
        limb(m,[(k,.013,.014),(k+v*.018-cross*.011,.014,.014),
                (k+v*.005-cross*.025,.012,.013)],GRIP,12)
    t = p-across*(side*.050)
    limb(m,[(t,.021,.020),(t+v*.022+across*(side*.010),.017,.016),
           (t+v*.042+across*(side*.019),.014,.014)],GRIP,12)
    box(m,p+cross*.033,(.073,.042,.025),CAST,.008)


def arms(m):
    left_hand = (-.311,.449,1.251)
    right_hand = (.050,.162,1.307)
    for side, end in ((-1,left_hand),(1,right_hand)):
        shoulder = Vector((side*.245,-.014,1.495))
        elbow = Vector((-.376,.180,1.274) if side<0 else (.337,-.033,1.252))
        hand = Vector(end)
        fore = hand-elbow
        wrist = hand-fore.normalized()*.061
        upper = elbow-shoulder
        limb(m,[(shoulder,.090,.097),(shoulder+upper*.25,.108,.105),
                (shoulder+upper*.58,.094,.099),(elbow,.073,.073),
                (elbow+fore*.30,.090,.081),(wrist,.046,.047)],CLOTH)
        limb(m,[(shoulder+upper*t,r,d) for t,r,d in (
            (-.11,.063,.075),(.02,.107,.112),(.24,.121,.117),
            (.44,.099,.105),(.61,.073,.080))],PLATE)
        marker = shoulder+upper*.32+Vector((side*.055,.080,.011))
        box(m,marker,(.104,.033,.055),VIOLET,.012,Matrix.Rotation(side*.22,3,"Z"))
        limb(m,[(elbow+fore*t,r,d) for t,r,d in (
            (.19,.081,.077),(.38,.094,.089),(.58,.085,.081),(.75,.060,.067)
        )],CAST)
        limb(m,[(wrist-fore*.12,.057,.057),(wrist,.056,.054)],VIOLET)
        fist(m,end,fore,side)


def legs(m):
    for side in (-1,1):
        hip = Vector((side*.117,-.016,1.012))
        knee = Vector((side*.167,.062 if side<0 else -.043,.527))
        ankle = Vector((side*.192,knee.y-.025,.142))
        limb(m,[(hip,.105,.113),(hip.lerp(knee,.25),.119,.116),
                (hip.lerp(knee,.64),.093,.091),(knee,.081,.079),
                (knee.lerp(ankle,.37),.087,.084),(ankle,.065,.062)],CLOTH)
        x,y,_ = knee
        panel(m,[(x-.078,y+.087,.629),(x+.079,y+.091,.635),
                 (x+.080,y+.089,.821),(x+.034,y+.110,.907),
                 (x-.074,y+.091,.875)],.035,PLATE,.013)
        box(m,(x,y+.072,.526),(.162,.084,.137),CAST,.020)
        box(m,(x,y+.119,.529),(.091,.021,.067),VIOLET,.009)
        panel(m,[(x-.067,y+.040,.142),(x+.078,y+.051,.144),
                 (x+.075,y+.082,.337),(x+.041,y+.098,.398),
                 (x-.041,y+.093,.393),(x-.074,y+.078,.320)],.039,PLATE,.011)
        x,y,_=ankle
        oval(m,[(0,x,y+.046,.083,.135),(.030,x,y+.046,.085,.137),
                (.048,x,y+.046,.081,.132)],RUBBER)
        oval(m,[(.042,x,y+.047,.081,.132),(.078,x,y+.043,.078,.124),
                (.133,x,y+.003,.072,.086),(.185,x,y-.009,.067,.078)],GRIP)
        box(m,(x,y+.107,.085),(.131,.101,.062),CAST,.013)


def bow(m):
    x=-.316
    # Graphic recurve contour and emissive sci-fi prop, not a functional rig.
    for side in (-1,1):
        def point(y, z):
            return (x,y,1.255+side*z)
        limb(m,[(point(y,z),w,d) for y,z,w,d in (
            (.464,.075,.048,.052),(.437,.193,.064,.045),
            (.368,.365,.047,.040),(.334,.507,.033,.032),
            (.390,.632,.023,.023),(.421,.671,.015,.017)
        )],RUBBER)
        limb(m,[(point(y,z),w,d) for y,z,w,d in (
            (.479,.156,.034,.013),(.425,.270,.033,.014),
            (.375,.388,.026,.014),(.356,.471,.017,.010)
        )],CAST)
        run(m,[(x-.043,*point(y,z)[1:]) for y,z in (
            (.443,.202),(.393,.315),(.362,.408)
        )],.009,VIOLET)
        rod(m,point(.418,.660),(x,.188,1.261),.0045,CAST,8)
        box(m,point(.435,.072),(.103,.103,.049),PLATE,.012)
    box(m,(x,.470,1.251),(.088,.091,.173),GRIP,.018)
    box(m,(x,.461,1.352),(.111,.107,.061),CAST,.012)
    box(m,(x,.459,1.152),(.103,.103,.056),CAST,.012)
    for y in (.397,.461,.518):
        box(m,(x-.049,y,1.301),(.023,.026,.043),AMBER,.004)
    limb(m,[((x,.197,1.288),.008,.009),((x,.565,1.288),.013,.013),
            ((x,.684,1.288),.019,.020),((x,.713,1.288),.004,.005)],AMBER,16)
    rod(m,(x,.229,1.287),(.038,.164,1.305),.007,CAST,10)


def quiver(m):
    start,end = Vector((-.103,-.213,1.116)), Vector((.175,-.235,1.709))
    v=(end-start).normalized()
    limb(m,[(start,.057,.060),(start.lerp(end,.23),.073,.073),
            (start.lerp(end,.81),.079,.080),(end,.084,.085)],GRIP)
    limb(m,[(end-v*.062,.088,.089),(end,.092,.090),(end+v*.022,.084,.082)],CAST)
    for i in (-1,0,1):
        a=end + Vector((i*.040,-.017,0))
        b=a+v*(.210-abs(i)*.027)
        rod(m,a,b,.011,CAST,12)
        limb(m,[(b-v*.059,.021,.022),(b-v*.028,.019,.021),
                (b,.013,.014)],VIOLET,12)
        box(m,(b.x,b.y-.011,b.z-.023),(.024,.018,.022),AMBER,.004)


def generate(output, save_blend):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    bpy.context.scene.unit_settings.system = "METRIC"
    mats = materials(PALETTE, SEED, "Archer", {OPTIC:.64, AMBER:1.55})
    root = empty("ArcherModel")
    root["reference"], root["forward"] = REFERENCE, "+Y in Blender; -Z in glTF"
    root["pose"] = "Static readiness, bow prop held upright"
    objects = [root]
    for tag, func in (("Armor",body),("Helmet",helmet),("Arms",arms),
                      ("Legs",legs),("Bow",bow),("Quiver",quiver)):
        builder = MeshBuilder("Archer_"+tag)
        func(builder)
        objects.append(builder.finish(mats,root,Vector((0,0,0))))
    points=np.asarray([tuple(v.co) for o in objects[1:] for v in o.data.vertices])
    low,high=points.min(0),points.max(0)
    assert np.isfinite(points).all() and abs(low[2])<1e-5 and 1.92<high[2]<2.02
    assert max(abs(low[0]),abs(high[0]))<.58 and max(abs(low[1]),abs(high[1]))<.72
    root["dimensions_m"] = list(map(float,high-low))
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = root
    assert bpy.ops.export_scene.gltf(filepath=str(output),export_format="GLB",use_selection=True,
        export_texcoords=True,export_normals=True,export_materials="EXPORT",
        export_animations=False,export_extras=True,export_yup=True,
        export_cameras=False,export_lights=False) == {"FINISHED"}
    data=output.read_bytes()
    magic,version,total,js_size,js_tag=struct.unpack_from("<4s4I",data)
    assert (magic,version,total,js_tag)==(b"glTF",2,len(data),0x4E4F534A)
    doc=json.loads(data[20:20+js_size])
    assert len(doc["meshes"])==6 and len(doc["materials"])==8
    assert all("bufferView" in img and "uri" not in img for img in doc["images"])
    assert all("uri" not in buf for buf in doc["buffers"])
    assert not doc.get("cameras") and "KHR_lights_punctual" not in doc.get("extensionsUsed",[])
    for mat in doc["materials"]:
        pbr=mat["pbrMetallicRoughness"]
        a,b=(doc["textures"][pbr[key]["index"]]["source"]
             for key in ("baseColorTexture","metallicRoughnessTexture"))
        assert a!=b, mat["name"]
    assert sum("emissiveTexture" in m for m in doc["materials"])==2
    tris=sum(doc["accessors"][p["indices"]]["count"]//3
             for m in doc["meshes"] for p in m["primitives"])
    assert 6000<tris<28000 and len(data)<6_000_000
    print(f"Archer: {high-low} m, {tris} triangles, {len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}")
    if save_blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(output_path("target/archer-stage/archer.blend",".blend")))


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output",default="assets/rts/archer.glb")
    parser.add_argument("--save-blend",action="store_true")
    args=parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    generate(output_path(args.output,".glb"),args.save_blend)
