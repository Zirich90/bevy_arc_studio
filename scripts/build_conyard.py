"""Generate Epsilon Construction Yard from the official isometric silhouette."""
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
from build_initiate import limb, materials
from build_lasher import MeshBuilder, box as bevel_box, empty, lathe, loft, output_path, prism, rod

SEED = 981742
REFERENCE = "https://mentalomega.com/images/bld/epsconyard.png"
DECK, BRONZE, BRASS, SILVER, PURPLE, LIGHT, COAL, WARNING = range(8)
PALETTE = (
    ("Oxide concrete and deck plate", (.374,.327,.244), .87, .08),
    ("Olive bronze structural skins", (.433,.362,.223), .54, .44),
    ("Worn golden structural edges", (.700,.545,.262), .44, .58),
    ("Pale galvanized roof", (.621,.655,.657), .49, .32),
    ("Epsilon violet enamel", (.361,.183,.532), .44, .26),
    ("Cool maintenance lights", (.49,.74,.88), .28, .14),
    ("Charcoal ribs and grilles", (.141,.163,.162), .67, .24),
    ("Amber industrial markers", (.924,.632,.253), .56, .13),
)


def box(m, center, size, material, bevel=.006, rotation=None):
    # One metal edge break for large plates. Small bars stay flat at RTS distance.
    bevel_box(m, center, size, material, bevel if bevel >= .010 else 0, rotation, segments=1)


def beam(m, a, b, width, depth, material, bevel=.012):
    a,b=Vector(a),Vector(b)
    along=b-a
    box(m,(a+b)*.5,(width,depth,along.length),material,bevel,
        along.to_track_quat("Z","Y").to_matrix())


def pipe(m, points, radius, material=COAL):
    limb(m,[(p,radius,radius) for p in points],material,12)


def bolts(m, points, axis=(0,0,1), material=SILVER, r=.035):
    for p in points:
        lathe(m,p,axis,[(0,r),(.018,r),(.024,r*.74)],material,6)


def flat_ring(m, x, y, z, outer, inner, material):
    lathe(m,(x,y,z),(0,0,1),
          [(0,inner),(0,outer),(.026,outer),(.026,inner)],
          material,40,closed=True)


def platform(m):
    outline=[(-3.73,-3.81),(2.74,-3.81),(3.55,-3.44),(3.89,-2.21),
             (3.89,.94),(3.59,1.30),(3.59,2.90),(3.01,3.45),
             (1.29,3.45),(.88,3.91),(-2.58,3.91),(-3.40,3.54),(-3.87,2.83),
             (-3.87,-3.39)]
    # Buried apron gives the raised deck a grounded low edge on sloped maps.
    prism(m,outline,-1.48,.10,COAL,.075)
    inset=[(x*.987,y*.984) for x,y in outline]
    prism(m,inset,.064,.217,DECK,.052)
    top=[(-3.53,-3.52),(2.74,-3.52),(3.51,-2.19),(3.51,.95),
         (3.16,2.97),(1.27,3.16),(.84,3.64),(-2.55,3.64),(-3.56,2.70)]
    prism(m,top,.194,.224,BRONZE,.015)
    for x0,x1,y0,y1 in [(-3.38,-.09,1.15,3.30),(.17,3.38,-2.89,1.17),(-3.28,-.11,-3.39,-2.36),
                        (.37,3.22,1.19,2.97)]:
        nx,ny=3,3
        for i in range(nx):
            for j in range(ny):
                dx,dy=(x1-x0)/nx,(y1-y0)/ny
                x,y=x0+(i+.5)*dx,y0+(j+.5)*dy
                box(m,(x,y,.233),(dx-.025,dy-.025,.030),
                    DECK if (i+2*j)%4 else BRONZE,.019)
    # Pale loading apron and faction badge set into dark deck.
    for side in (-1,1):
        x=-1.48+side*1.24
        box(m,(x,2.08,.260),(.21,2.16,.080),SILVER,.029)
        for y in (1.24,1.57,1.90,2.23,2.56,2.89):
            box(m,(x,y,.304),(.084,.056,.012),COAL,.007)
    for i in range(7):
        box(m,(-1.48,1.02+i*.084,.323-i*.009),(2.20,.075,.076),
            SILVER,.012)
    emblem=(-1.49,2.81)
    lathe(m,(*emblem,.253),(0,0,1),[(0,.64),(.039,.64),(.062,.59)],COAL,40)
    flat_ring(m,*emblem,.307,.555,.500,SILVER)
    # Stylized Epsilon spear and two separated swept wings.
    for silhouette in [
        [(-.07,-.39),(.07,-.39),(.072,.08),(.166,.11),(0,.433),(-.166,.11),(-.072,.08)],
        [(-.15,-.242),(-.367,-.184),(-.466,.009),(-.371,.154),(-.259,.002),(-.12,-.067)],
        [(.15,-.242),(.12,-.067),(.259,.002),(.371,.154),(.466,.009),(.367,-.184)],
    ]:
        prism(m,[(emblem[0]+x,emblem[1]+y) for x,y in silhouette],.303,.335,PURPLE,.009)
    for x,y in [(-3.5,2.8),(-2.63,3.56),(-.71,3.53),(.90,3.46),(3.31,2.68),
                (3.58,1.21),(3.54,-2.69),(-3.53,-3.49)]:
        box(m,(x,y,.266),(.124,.285,.057),BRASS,.020)
    bolts(m,[(x,y,.258) for x,y in [(-3.66,-1.23),(-3.66,.45),(3.54,-1.06),(3.54,.69),
                                    (.72,3.19),(-2.75,3.19),(-2.73,-3.38),(.92,-3.36)]])


CX=-1.53
SPRING=1.96
ARC=1.25


def arch(m, y0, y1, radius, rise, thickness, material, a=0,b=math.pi):
    angles=np.linspace(a,b,22)
    outer=[(CX+radius*math.cos(t),SPRING+rise*math.sin(t)) for t in angles]
    inner=[(CX+(radius-thickness)*math.cos(t),SPRING+(rise-thickness)*math.sin(t))
           for t in reversed(angles)]
    loft(m,[[(x,y,z) for x,z in outer+inner] for y in (y0,y1)],material,
         smooth=True)


def hangar(m):
    for x in (CX-1.17,CX+1.17):
        box(m,(x,-.88,1.16),(.34,3.43,1.88),BRONZE,.078)
        box(m,(x,-.90,.40),(.61,3.62,.31),COAL,.054)
        for y in (-2.21,-1.46,-.72,.03,.73):
            box(m,(x-.014,y,1.18),(.399,.052,1.43),COAL,.012)
    arch(m,-2.59,.84,1.29,ARC,.105,SILVER)
    for y in (-2.46,-1.86,-1.23,-.57,.08,.68):
        arch(m,y-.045,y+.045,1.33,1.305,.091,COAL)
        arch(m,y-.031,y+.031,1.353,1.327,.055,SILVER)
    for y in (-2.65,.82):
        arch(m,y-.105,y+.103,1.446,1.38,.171,BRONZE)
        arch(m,y-.13,y+.12,1.473,1.398,.064,BRASS)
    arch(m,.77,.99,1.385,1.42,.147,COAL)
    arch(m,.83,1.005,1.414,1.429,.078,PURPLE,.28,math.pi-.25)
    arch(m,.959,1.030,1.378,1.339,.070,BRASS)
    for x in (CX-1.31,CX+1.31):
        box(m,(x,.900,1.16),(.28,.35,1.82),COAL,.047)
        box(m,(x,.993,1.43),(.102,.088,1.40),BRASS,.016)
        for z in (.66,.94,1.22,1.50,1.78):
            box(m,(x,.951,z),(.340,.054,.041),BRONZE,.013)
    # Recessed segmented factory shutter. The arch silhouette is cut into the slats.
    for i in range(17):
        z=.39+i*.151
        dz=max(0,(z+.075-SPRING)/1.105)
        width=2.18*math.sqrt(max(.009,1-dz*dz))
        box(m,(CX,.861,z),(width,.139,.133),COAL,.021)
        box(m,(CX,.934,z+.034),(width*.974,.019,.026),BRONZE,.008)
    box(m,(CX,.950,.352),(2.25,.092,.110),BRASS,.019)
    for x in (CX-.93,CX+.93):
        box(m,(x,.998,1.603),(.103,.078,.278),COAL,.023)
        box(m,(x,1.042,1.606),(.061,.011,.164),LIGHT,.011)
    for y in (-2.20,-1.38,-.55,.25):
        box(m,(CX-1.356,y,1.30),(.076,.521,.482),COAL,.041)
        for i in range(5):
            box(m,(CX-1.400,y,1.139+i*.081),(.045,.483,.024),BRONZE,.006)
    for i in range(4):
        y=-.20+i*.263
        pipe(m,[(CX-1.213,y,.294),(CX-1.495,y,.354),(CX-1.624,y,.484),
                (CX-1.674,y,.704),(CX-1.674,y,.998),(CX-1.637,y,1.093)],.070,PURPLE)
        box(m,(CX-1.675,y,.764),(.097,.178,.101),COAL,.021)
    # Raked outer buttresses with gold rails and a dark segmented face.
    for y in (-2.38,.48):
        profile=[(CX-1.26,2.94),(CX-1.49,2.87),(CX-1.53,1.79),
                 (CX-1.67,.89),(CX-2.11,.314),(CX-2.32,.283),
                 (CX-2.31,.42),(CX-1.86,1.21),(CX-1.70,2.95)]
        loft(m,[[(x,yy,z) for x,z in profile] for yy in (y-.28,y+.28)],COAL,bevel=.033)
        for yy in (y-.284,y+.284):
            pipe(m,[(CX-1.65,yy,2.94),(CX-1.66,yy,2.15),
                    (CX-1.80,yy,1.21),(CX-2.26,yy,.351)],.056,BRASS)
        for z,x in ((.83,CX-1.94),(1.22,CX-1.79),(1.54,CX-1.71),(1.86,CX-1.68)):
            box(m,(x,y,z),(.095,.497,.031),SILVER,.008)




def workshop(m):
    # Open-sided support bay, flared to the deck at the front.
    for offset in (0,.82):
        x=2.09+offset
        side=[(1.55,.265),(1.16,.321),(.60,1.45),(.33,2.53),(-.14,3.23),
              (-1.16,3.62),(-1.48,3.54),(-1.37,1.94),(-.71,.28)]
        loft(m,[[(xx,y,z) for y,z in side] for xx in (x-.10,x+.10)],BRONZE,bevel=.056)
        pipe(m,[(x+.103,1.33,.305),(x+.103,.69,1.32),(x+.103,.40,2.45),
                (x+.103,-.20,3.24),(x+.103,-1.21,3.61)],.058,BRASS)
        for j in range(8):
            y=1.15-j*.065
            z=.39+j*.091
            box(m,(x,y,z),(.249,.05,.029),SILVER,.007)
    box(m,(1.56,-2.08,.71),(1.42,1.69,.96),COAL,.088)
    box(m,(1.52,-2.09,1.22),(1.32,1.65,.18),BRONZE,.044)
    for x in (1.11,2.61):
        lathe(m,(x,-1.94,1.25),(0,0,1),
              [(0,.264),(.22,.264),(1.57,.264),(1.67,.208),(1.72,.128)],
              COAL,32)
        for h in (.23,.59,1.1,1.50):
            flat_ring(m,x,-1.94,1.25+h,.278,.247,BRASS)
        lathe(m,(x,-1.94,2.88),(0,0,1),
              [(0,.162),(.29,.157),(.329,.20),(.38,.20),(.405,.133)],SILVER,20)
    box(m,(1.65,-2.95,1.48),(1.27,.72,2.48),COAL,.061)
    box(m,(1.65,-2.95,2.713),(1.34,.77,.120),BRONZE,.032)
    for x in (1.20,1.70,2.11):
        lathe(m,(x,-2.94,2.758),(0,0,1),[(0,.164),(.048,.164),(.101,.118)],BRASS,18)
    for z in (1.56,1.75,1.94,2.13):
        box(m,(1.65,-2.572,z),(.89,.056,.055),BRONZE,.008)
    for x,y,h in [(1.20,-2.94,3.97),(1.70,-2.96,4.13),(2.11,-2.91,3.92)]:
        rod(m,(x,y,2.69),(x,y,h),.093,BRONZE,16)
        lathe(m,(x,y,h-.19),(0,0,1),[(0,.142),(.12,.142),(.17,.074)],COAL,16)
    for x,y in ((1.12,-1.11),(2.39,-.81),(2.84,-1.29)):
        pipe(m,[(x,y,.27),(x,y,.67),(x-.12,y,.90),(x-.32,y,1.01),
                (x-.45,y-.28,1.01),(x-.45,y-.44,1.23),(x-.45,y-.50,2.02)],.108,COAL)
        box(m,(x,y,.562),(.29,.28,.416),BRASS,.044)
        for d in (-.082,.082):
            box(m,(x+d,y+.15,.566),(.024,.061,.244),BRONZE,.006)
    box(m,(2.83,-2.72,2.12),(.71,.47,2.15),COAL,.062)
    prism(m,[(2.44,-2.99),(3.14,-2.99),(3.14,-2.52),(2.44,-2.52)],
          3.147,3.248,BRASS,.047)
    for i in range(7):
        box(m,(2.83,-2.474,1.701+i*.202),(.523,.051,.049),BRONZE,.008)
    bolts(m,[(x,-2.645,3.253) for x in (2.57,2.82,3.06)])


def crane(m):
    # Brass turret on the front-left pillar and the visible two-rail folded crane.
    x,y=2.43,.64
    lathe(m,(x,y,.276),(0,0,1),[(0,.49),(.19,.49),(.25,.435),(1.43,.393),(1.50,.419)],
          COAL,32)
    for h,r in ((.26,.445),(.86,.420),(1.61,.464)):
        flat_ring(m,x,y,.276+h,r,r-.079,BRASS)
    lathe(m,(x,y,1.795),(0,0,1),
          [(0,.459),(.17,.501),(.28,.447),(.43,.305),(.47,.159)],BRASS,36)
    for i in range(10):
        t=i*math.tau/10
        box(m,(x+.395*math.cos(t),y+.395*math.sin(t),2.110),
            (.117,.075,.105),SILVER,.011,Matrix.Rotation(t,3,"Z"))
    rod(m,(x,y,2.175),(x,y,2.53),.23,COAL,20)
    crest=[
        (x,-1.56,3.99),(x,-.81,3.89),(x,-.08,3.59),(x,.66,3.23),(x,1.17,2.83)
    ]
    for d in (-.155,.155):
        for p,q in zip(crest,crest[1:]):
            a=(p[0]+d,p[1],p[2]); b=(q[0]+d,q[1],q[2])
            beam(m,a,b,.108,.116,BRASS,.018)
            beam(m,(a[0],a[1],a[2]-.264),(b[0],b[1],b[2]-.264),.091,.092,BRONZE)
            beam(m,(a[0],a[1],a[2]-.26),b,.052,.053,BRASS,.008)
    for px,py,pz in crest:
        beam(m,(px-.194,py,pz),(px+.194,py,pz),.085,.094,SILVER)
        beam(m,(px-.194,py,pz-.25),(px+.194,py,pz-.25),.074,.074,BRASS)
    beam(m,(x,-1.39,3.69),(x,1.04,2.59),.245,.183,PURPLE,.031)
    beam(m,(x,y,2.31),(x,-.53,3.42),.206,.233,COAL,.029)
    beam(m,(x+.232,y,2.12),(x+.232,-.42,3.24),.086,.086,SILVER)
    box(m,(x,1.190,2.670),(.480,.361,.326),COAL,.077)
    rod(m,(x,1.191,2.608),(x,1.191,2.117),.033,COAL,12)
    beam(m,(x,1.191,2.205),(x+.29,1.191,2.008),.111,.115,SILVER,.017)
    beam(m,(x,1.191,2.205),(x-.29,1.191,2.008),.111,.115,SILVER,.017)
    for d in (-.25,.25):
        box(m,(x+d,1.191,1.999),(.160,.151,.107),BRASS,.027)


def crown(m):
    # Purple vertical screens and the black split spire rising above the roof.
    for x,y,z,w in [(-.42,-2.94,3.56,.57),(-1.07,-3.03,3.91,.73),(-2.91,-2.62,3.25,.48)]:
        outline=[(x-w*.50,z-.50),(x+w*.5,z-.50),(x+w*.5,z+.35),(x-w*.34,z+.19)]
        loft(m,[[(X,Y,Z) for X,Z in outline] for Y in (y-.073,y+.073)],PURPLE,bevel=.031)
        for i in range(len(outline)):
            xa,za=outline[i]
            xb,zb=outline[(i+1)%len(outline)]
            beam(m,(xa,y+.020,za),(xb,y+.020,zb),.061,.064,BRASS)
        rod(m,(x,y,2.245),(x,y,z),.091,COAL,12)
    x,y=-2.34,-2.64
    box(m,(x,y,2.73),(1.21,.99,.825),COAL,.102)
    prism(m,[(x-.59,y-.45),(x+.59,y-.45),(x+.59,y+.45),(x-.59,y+.45)],
          3.09,3.25,BRASS,.068)
    lathe(m,(x,y,3.234),(0,0,1),
          [(0,.49),(.105,.485),(.27,.377),(.43,.252),(.48,.126)],
          SILVER,32)
    for i in range(8):
        t=i*math.tau/8
        pipe(m,[(x+.483*math.cos(t),y+.483*math.sin(t),3.29),
                (x+.421*math.cos(t),y+.421*math.sin(t),3.47),
                (x+.197*math.cos(t),y+.197*math.sin(t),3.68)],.032,COAL)
    lathe(m,(x,y,3.696),(0,0,1),[(0,.142),(.27,.167),(.72,.137),
                                (.90,.108),(1.01,.088)],COAL,24)
    lathe(m,(x,y,4.475),(0,0,1),[(0,.209),(.132,.226),(.183,.213),
                                (.266,.151),(.302,.099)],SILVER,24)
    lathe(m,(x,y,4.609),(0,0,1),[(0,.215),(.038,.211)],LIGHT,24)
    for d in (-1,1):
        outline=[
            (x+d*.178,4.405),(x+d*.430,4.470),(x+d*.352,5.016),
            (x+d*.172,5.597),(x+d*.109,5.639),(x+d*.133,5.061),
        ]
        loft(m,[[(X,Y,Z) for X,Z in outline] for Y in (y-.067,y+.067)],COAL,bevel=.012)
        beam(m,(x+d*.258,y+.071,4.46),(x+d*.149,y+.071,5.54),.038,.043,BRONZE)
    rod(m,(x,y,4.729),(x,y,5.279),.027,COAL,10)


def services(m):
    for x,y,sz in [(-3.24,1.81,.88),(-3.18,2.50,.71),(-.10,2.73,.83),(.33,1.91,1.03),
                   (3.23,.60,.87),(2.99,-2.91,.68)]:
        lathe(m,(x,y,.247),(0,0,1),[(0,.194*sz),(.067,.224*sz),(.489*sz,.224*sz),
                                    (.564*sz,.188*sz)],COAL,24)
        lathe(m,(x,y,.229+.564*sz),(0,0,1),[(0,.194*sz),(.064,.174*sz)],SILVER,24)
        flat_ring(m,x,y,.369,.230*sz,.176*sz,BRONZE)
    for x,y in ((-3.10,.95),(-3.45,-1.08),(.44,2.62),(2.08,2.48),(3.15,1.66)):
        box(m,(x,y,.431),(.424,.347,.378),COAL,.044)
        box(m,(x,y,.638),(.369,.288,.089),BRONZE,.025)
        box(m,(x,y+.178,.461),(.197,.026,.076),WARNING,.009)
    for x,y in ((-2.89,1.58),(-.063,1.65),(.34,2.88),(2.92,1.55),(-3.39,-2.80)):
        rod(m,(x,y,.25),(x,y,.449),.052,COAL,12)
        box(m,(x,y,.457),(.132,.115,.112),BRONZE,.022)
        box(m,(x,y+.057,.467),(.067,.012,.055),LIGHT,.007)
    # Disconnected deck seams, drains and striping are geometry, not source artwork.
    for x,y in ((-3.02,1.29),(-.02,1.44),(1.44,2.44),(3.19,.76),(-3.18,-2.97)):
        box(m,(x,y,.272),(.305,.239,.039),COAL,.018)
        for k in range(5):
            box(m,(x,y-.08+k*.04,.296),(.263,.014,.016),SILVER,.004)
    for i in range(8):
        box(m,(.508+i*.197,1.19,.266),(.107,.278,.012),WARNING,.003,
            Matrix.Rotation(-.40,3,"Z"))


def generate(output, save_blend):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    bpy.context.scene.unit_settings.system="METRIC"
    mats=materials(PALETTE,SEED,"ConYard",{LIGHT:.68})
    root=empty("ConYardModel")
    root["reference"]=REFERENCE
    root["forward"]="+Y in Blender; -Z in glTF"
    objects=[root]
    for name, func in (("Platform",platform),("Hangar",hangar),("Workshop",workshop),
                       ("Crane",crane),("Crown",crown),("Services",services)):
        m=MeshBuilder("ConYard_"+name)
        func(m)
        objects.append(m.finish(mats,root,Vector((0,0,0))))
    points=np.asarray([tuple(v.co) for o in objects[1:] for v in o.data.vertices])
    low,high=points.min(0),points.max(0)
    assert np.isfinite(points).all() and -1.51<low[2]<-1.45 and 5.50<high[2]<5.66
    assert max(abs(low[0]),abs(high[0]),abs(low[1]),abs(high[1]))<=4.0
    root["dimensions_m"]=list(map(float,high-low))
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active=root
    assert bpy.ops.export_scene.gltf(filepath=str(output),export_format="GLB",use_selection=True,
        export_texcoords=True,export_normals=True,export_materials="EXPORT",
        export_animations=False,export_extras=True,export_yup=True,
        export_cameras=False,export_lights=False)=={"FINISHED"}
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
    assert sum("emissiveTexture" in m for m in doc["materials"])==1
    tris=sum(doc["accessors"][p["indices"]]["count"]//3
             for m in doc["meshes"] for p in m["primitives"])
    assert 6000<tris<38000 and len(data)<7_000_000, (tris,len(data))
    print(f"ConYard: {high-low} m, {tris} triangles, {len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}")
    if save_blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(output_path("target/conyard-stage/conyard.blend",".blend")))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output",default="assets/rts/conyard.glb")
    parser.add_argument("--save-blend",action="store_true")
    args=parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    generate(output_path(args.output,".glb"),args.save_blend)
