"""Clean-room Epsilon Ore Refinery based on the official Mental Omega silhouette."""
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
from build_bioreactor import flat_ring
from build_conyard import beam, bolts, box, pipe
from build_initiate import materials
from build_lasher import MeshBuilder, empty, lathe, loft, output_path, prism

SEED = 8813927
REFERENCE = "https://mentalomega.com/images/bld/epsorerefinery.png"
DECK, BRONZE, BRASS, STEEL, PURPLE, ORE, COAL, GLASS = range(8)
PALETTE = (
    ("Industrial oxide deck", (.343,.292,.206), .88, .09),
    ("Olive-bronze chassis", (.393,.336,.245), .55, .42),
    ("Worn brass casing and joints", (.654,.496,.254), .42, .61),
    ("Weathered galvanized steel", (.581,.622,.623), .43, .51),
    ("Epsilon violet enamel", (.380,.189,.517), .45, .24),
    ("Amber ore and light markers", (.915,.597,.159), .44, .29),
    ("Graphite ribs and conduits", (.132,.157,.166), .65, .32),
    ("Pale reservoir glass", (.620,.687,.672), .22, .10),
)
TANKS = [(-1.89,-.758),(1.89,-1.047)]


def footing(m):
    base=[(-2.77,-3.40),(2.42,-3.40),(2.98,-3.057),(3.15,-2.49),
          (3.00,-.877),(3.16,-.183),(3.045,1.365),(2.445,1.597),
          (2.169,2.591),(1.724,2.990),(1.50,3.666),(-1.43,3.666),
          (-1.70,3.42),(-2.36,3.176),(-2.51,2.717),(-2.78,2.602),
          (-2.91,1.114),(-3.125,.550),(-3.125,-2.652)]
    prism(m,base,-1.35,.089,COAL,.062)
    prism(m,[(x*.987,y*.988) for x,y in base],.066,.224,DECK,.041)
    for x in (-2.56,-1.82,-1.08,-.34,.40,1.14,1.88,2.62):
        for i,y in enumerate((-2.774,-2.00,-1.226,-.45,.323,1.097,1.87,2.64)):
            if (i>4 and abs(x)>2.0) or (i>5 and abs(x)>1.80):
                continue
            box(m,(x,y,.237),(.712,.748,.059),BRONZE if int((x+y)*2.9)%5==0 else DECK,.015)
    for y in (2.03,2.59,3.15):
        box(m,(0,y,.293),(2.21,.533,.105),BRONZE,.021)
        for x in (-.728,0,.728):
            box(m,(x,y+.15,.350),(.613,.066,.016),COAL,.004)
    for x,y in ((-2.825,.89),(2.931,1.10),(-2.847,-2.43),(2.805,-2.70),
                (-1.32,3.309),(1.34,3.306),(-2.02,2.707),(2.08,2.545)):
        box(m,(x,y,.272),(.122,.236,.046),BRASS,.014)
        bolts(m,[(x,y,.302)],r=.025)
    for x,y in ((-1.93,1.974),(2.045,1.137),(-2.51,-2.331),(2.49,-2.581)):
        box(m,(x,y,.310),(.403,.431,.078),COAL,.018)
        for z in range(4):
            box(m,(x,y-.135+z*.09,.351),(.332,.043,.031),STEEL,.006)


def arch(m,y0,y1,radius,rise,mat,thickness,lo=0.,hi=math.pi):
    arc=np.linspace(lo,hi,22)
    outside=[(radius*math.cos(t),1.713+rise*math.sin(t)) for t in arc]
    inside=[((radius-thickness)*math.cos(t),1.713+(rise-thickness)*math.sin(t))
            for t in reversed(arc)]
    loft(m,[[(x,y,z) for x,z in outside+inside] for y in (y0,y1)],mat,smooth=True)


def processing(m):
    # Barrel vault and banded crusher housing, lower and darker than the two tanks.
    for side in (-1,1):
        box(m,(side*.989,-.346,1.00),(.366,3.105,1.507),COAL,.077)
        box(m,(side*1.095,-.356,.463),(.262,3.190,.347),BRONZE,.045)
        box(m,(side*1.224,-.419,.998),(.124,2.733,.758),BRONZE,.038)
    arch(m,-1.946,1.161,1.184,.872,COAL,.131)
    for y in (-1.708,-1.257,-.775,-.280,.209,.696):
        arch(m,y-.064,y+.064,1.216,.900,STEEL,.065)
        arch(m,y+.065,y+.118,1.194,.881,BRONZE,.042)
        for side in (-1,1):
            x=side*1.010
            z=1.713+.887*math.sqrt(1-(x/1.204)**2)
            box(m,(x,y,z+.041),(.135,.136,.091),COAL,.016)
    arch(m,1.070,1.307,1.219,.914,COAL,.172)
    arch(m,1.307,1.372,1.230,.913,BRASS,.069)
    arc=np.linspace(0,math.pi,18)
    opening=[(-1.044,.748),(1.044,.748)]+[(1.044*math.cos(t),1.713+.710*math.sin(t)) for t in arc]
    loft(m,[[(x,y,z) for x,z in opening] for y in (1.004,1.066)],COAL)
    for side in (-1,1):
        x=side*1.007
        box(m,(x,1.203,1.015),(.251,.342,1.428),BRASS,.049)
        box(m,(x,1.395,1.388),(.116,.035,.264),COAL,.027)
        for z in (1.31,1.429):
            box(m,(x,1.421,z),(.052,.022,.049),ORE,.007)
        # Three galvanized pipes sweep over the graphite housing's flank.
        for q,z in enumerate((1.102,1.307,1.514)):
            pipe(m,[(side*1.096,1.061,z),(side*1.236,.967,z+.019),
                    (side*1.276,.772,z+.058),(side*1.286,-.793,z+.123),
                    (side*1.326,-1.032,z+.193),(side*1.441,-1.140,z+.206)],.048,STEEL)
            box(m,(side*1.290,.541,z+.069),(.131,.223,.161),BRONZE,.025)
            bolts(m,[(side*1.363,.546,z+.093)],axis=(side,0,0),material=BRASS,r=.029)
        for y in (-.427,.139,.667):
            box(m,(side*1.259,y,.642),(.093,.234,.206),COAL,.021)
            for i in range(3):
                box(m,(side*1.315,y+(.07*i)-.07,.645),(.043,.026,.141),PURPLE,.007)
    box(m,(0,-1.405,2.886),(1.631,.728,.563),COAL,.063)
    box(m,(0,-1.406,3.137),(1.675,.740,.108),BRONZE,.032)
    for x in (-.66,-.49,.49,.66):
        box(m,(x,-1.159,3.198),(.135,.079,.047),BRASS,.009)
    # Two stepped top funnels with a striped rim and separate flanges.
    for x,y,z,r in ((0,-.842,2.498,.496),(-.332,-1.420,2.525,.284)):
        lathe(m,(x,y,z),(0,0,1),[(0,r),(.113,r),(.261,r*.89),
            (.400,r*.665),(.821,r*.565),(.864,r*.450)],STEEL,34)
        flat_ring(m,x,y,z+.138,r*1.027,r*.839,BRASS)
        flat_ring(m,x,y,z+.464,r*.761,r*.519,PURPLE)
        lathe(m,(x,y,z+.817),(0,0,1),[(0,r*.587),(.083,r*.581),(.096,r*.472)],COAL,28)
        flat_ring(m,x,y,z+.911,r*.527,r*.336,STEEL)
        for side in (-1,1):
            beam(m,(x+side*r*.881,y,z+.09),(x+side*r*.547,y,z+.724),.047,.054,BRONZE,.008)


def reservoirs(m):
    for x,y in TANKS:
        side=-1 if x<0 else 1
        lathe(m,(x,y,0),(0,0,1),[(.346,.474),(.465,.492),(.764,.513),
              (.939,.654),(1.027,.729),(1.184,.786),(1.262,.794)],COAL,36)
        flat_ring(m,x,y,1.004,.758,.652,BRONZE)
        flat_ring(m,x,y,1.264,.817,.730,STEEL)
        lathe(m,(x,y,0),(0,0,1),[(2.455,.784),(2.610,.784),(2.826,.741),
                                (3.059,.614),(3.188,.449),(3.214,.298)],STEEL,40)
        flat_ring(m,x,y,2.477,.801,.722,BRONZE)
        lathe(m,(x,y,0),(0,0,1),[(3.183,.334),(3.258,.336),(3.311,.284),
                                (3.349,.228)],BRASS,28)
        # Forebody jacket retains the ochre load under a pale shoulder.
        lathe(m,(x,y,0),(0,0,1),[(1.288,.630),(1.355,.688),(1.532,.719),
                               (2.133,.719),(2.189,.690),(2.210,.607)],BRASS,42)
        flat_ring(m,x,y,2.173,.728,.651,BRONZE)
        for i in range(3):
            theta=1.05*side+i*math.tau/3
            u,v=math.cos(theta),math.sin(theta)
            front=[(x+u*r-.142*v,y+v*r+.142*u,z) for r,z in (
                (.483,1.083),(.638,.854),(.730,.613),(.966,.374),(1.075,.260))]
            back=[(X+.273*v,Y-.273*u,Z-.082) for X,Y,Z in front]
            loft(m,[front+[(front[-1][0],front[-1][1],.235),(front[0][0],front[0][1],.246)],
                    back+[(back[-1][0],back[-1][1],.235),(back[0][0],back[0][1],.246)]],
                 PURPLE,bevel=.020)
            pipe(m,[(x+u*r,y+v*r,z) for r,z in (
                (.508,1.082),(.651,.850),(.741,.602),(.948,.385),(1.076,.275))],.040,BRASS)
        x1=x+side*.701
        beam(m,(x1,y+.19,1.31),(x1,y+.19,2.461),.056,.065,BRONZE)
        for z in (1.531,1.758,1.981,2.219):
            box(m,(x1+side*.024,y+.205,z),(.045,.081,.049),BRASS,.006)
        # The flanged return duct is a stationary industrial tube from the artwork.
        tube=[(x,y,3.282),(x,y,3.432),(x-side*.096,y-.028,3.580),
              (x-side*.305,y-.051,3.672),(x-side*.552,y-.118,3.584),
              (x-side*.775,y-.216,3.386),(x-side*1.064,y-.339,3.263),
              (x-side*1.223,y-.415,3.163)]
        pipe(m,tube,.167,COAL)
        for i in (1,4,6):
            p=Vector(tube[i]); axis=Vector(tube[i+1])-Vector(tube[i-1])
            lathe(m,p,axis,[(-.063,.192),(.057,.192),(.070,.178)],STEEL,22)
        path=[(x-side*.327,y+.575,1.862),(x-side*.518,y+.721,1.884),
              (x-side*.652,y+.782,1.731),(x-side*.721,y+.786,1.504),
              (x-side*.613,y+.804,1.275),(x-side*.461,y+.804,1.154),
              (x-side*.308,y+.727,1.091)]
        pipe(m,path,.132,COAL)
        for i in (1,4):
            p=Vector(path[i]); axis=Vector(path[i+1])-Vector(path[i-1])
            lathe(m,p,axis,[(-.057,.153),(.066,.153)],STEEL,20)


def beacon(m):
    y=-2.536
    x=.064
    for z,w,d,mat in ((.25,.888,.609,COAL),(.466,.844,.593,BRONZE),
            (1.397,.779,.575,COAL),(2.391,.740,.532,BRONZE),(3.399,.793,.656,PURPLE),
            (3.526,.838,.712,BRONZE)):
        box(m,(x,y,z+.096),(w*2,d*2,.192),mat,.033)
    core=[(x-.715,y-.498),(x+.720,y-.501),(x+.720,y+.505),(x-.715,y+.506)]
    prism(m,core,.413,3.534,BRONZE,.049)
    for side in (-1,1):
        ramp=[(x+side*1.16,y+.103,.229),(x+side*.944,y+.105,.414),
              (x+side*.807,y+.112,1.122),(x+side*.773,y+.108,2.108),
              (x+side*.763,y+.103,3.625)]
        pipe(m,ramp,.069,BRASS)
        band=[(x+side*.52,3.809),(x+side*.919,3.785),(x+side*.882,3.573),
              (x+side*.721,3.482),(x+side*.52,3.542)]
        loft(m,[[(X,Y,Z) for X,Z in band] for Y in (y-.669,y+.205)],PURPLE,bevel=.027)
        for z in (1.005,1.271,1.535,1.806,2.071,2.346,2.604,2.902,3.173):
            box(m,(x+side*.751,y,z),(.088,.871,.079),BRASS,.013)
        box(m,(x+side*.741,y-.249,2.776),(.143,.246,1.457),PURPLE,.023)
    lathe(m,(x,y,3.622),(0,0,1),[(0,.419),(.126,.395),(.249,.299),(.687,.239),
                                       (.915,.153)],COAL,27)
    for side in (-1,1):
        beam(m,(x+side*.397,y,3.729),(x+side*.113,y,4.574),.073,.089,BRASS,.011)
    lathe(m,(x,y,4.505),(0,0,1),[(0,.119),(.053,.272),(.154,.323),(.274,.299),
                                        (.357,.181),(.385,.090)],STEEL,30)
    flat_ring(m,x,y,4.550,.275,.199,COAL)
    for side in (-1,1):
        tip=[(x+side*.158,4.840),(x+side*.347,4.890),(x+side*.307,5.174),
             (x+side*.196,5.596),(x+side*.149,6.067),(x+side*.106,6.122),
             (x+side*.104,5.632),(x+side*.117,5.057)]
        loft(m,[[(X,Y,Z) for X,Z in tip] for Y in (y-.061,y+.061)],BRONZE,bevel=.012)
        beam(m,(x+side*.247,y+.068,4.887),(x+side*.127,y+.068,6.061),.043,.050,BRASS,.008)


def unloading(m):
    # A fixed conveyor and decorative ore load, with no harvesting logic.
    for i in range(12):
        y=1.195+i*.173
        z=1.503-i*.106
        cross=Matrix.Rotation(-.538,3,"X")
        box(m,(0,y,z),(1.322,.177,.129),COAL,.013,cross)
        box(m,(0,y+.036,z+.044),(1.271,.072,.061),STEEL,.013,cross)
        box(m,(0,y+.064,z+.079),(1.109,.031,.039),BRONZE,.005,cross)
        for x in (-.535,.535):
            box(m,(x,y,z+.068),(.124,.141,.051),COAL,.010,cross)
    for side in (-1,1):
        path=[(side*.766,1.122,1.737),(side*.773,1.473,1.549),
              (side*.798,1.998,1.192),(side*.880,2.586,.813),
              (side*.988,3.125,.429),(side*1.072,3.407,.378)]
        pipe(m,path,.054,STEEL)
        pipe(m,[(x+side*.104,y-.074,z-.113) for x,y,z in path],.053,BRASS)
        for i in (1,3,5):
            x,y,z=path[i]
            beam(m,(x+side*.075,y,z-.115),(x+side*.187,y-.136,.304),.103,.107,COAL,.012)
            box(m,(x+side*.172,y-.144,.308),(.228,.277,.103),BRONZE,.018)
    # Faceted, varied slag. Rough gold bodies and a few luminous amber faces.
    rng=np.random.default_rng(SEED)
    for i in range(54):
        ux,uy=rng.uniform(-1,1,2)
        atten=max(.0,1-(abs(ux)+abs(uy))*.60)
        x=ux*.703
        y=2.942+uy*.458
        lift=max(.353, 1.565-(y-1.195)*(.106/.173))
        z=lift+atten*rng.uniform(.015,.192)
        sx,sy,sz=rng.uniform(.052,.155,3)*np.array((1.1,1.0,1.23))
        angles=np.linspace(0,math.tau,5,endpoint=False)+rng.uniform(0,math.tau)
        rings=[]
        for h,scale in ((-.50,1.),(.125,.94),(.60,.36)):
            rings.append([(x+sx*scale*math.cos(t)+.15*h*sx,
                           y+sy*scale*math.sin(t),z+sz*(h+rng.uniform(-.15,.14))) for t in angles])
        loft(m,rings,ORE if i%5 in (0,2,3) else BRASS)
    for side in (-1,1):
        for z,y in ((.617,1.038),(.345,2.664)):
            box(m,(side*1.35,y,z),(.317,.292,.229),COAL,.034)
            box(m,(side*1.35,y+.147,z+.037),(.106,.022,.062),ORE,.008)


def services(m):
    for x,y in ((-2.10,1.261),(-1.791,1.583),(1.80,1.063),(2.294,1.101),
                (-2.829,-1.20),(2.68,-1.679),(-1.490,-2.843)):
        lathe(m,(x,y,.265),(0,0,1),[(0,.138),(.042,.174),(.369,.174),
                                (.420,.151),(.453,.139)],BRONZE,20)
        flat_ring(m,x,y,.399,.179,.151,COAL)
        lathe(m,(x,y,.663),(0,0,1),[(0,.158),(.071,.146)],BRASS,18)
    for x,y in ((-2.366,2.36),(1.657,2.634),(-2.756,-2.217),(2.675,-2.001),(2.696,.578)):
        box(m,(x,y,.454),(.386,.315,.341),COAL,.048)
        box(m,(x,y,.636),(.349,.287,.074),BRONZE,.021)
        box(m,(x,y+.162,.515),(.151,.029,.074),PURPLE,.011)


def glass(m,x,y):
    lathe(m,(x,y,0),(0,0,1),[(1.262,.766),(1.375,.783),(1.565,.789),
        (2.401,.789),(2.495,.776),(2.540,.748)],GLASS,44)


def generate(output, save_blend):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    bpy.context.scene.unit_settings.system="METRIC"
    mats=materials(PALETTE,SEED,"EpsilonOreRefinery",{ORE:.58})
    mats[GLASS].node_tree.nodes.get("Principled BSDF").inputs["Alpha"].default_value=.31
    mats[GLASS].use_backface_culling=True
    root=empty("EpsilonOreRefineryModel")
    root["reference"]=REFERENCE
    root["forward"]="+Y in Blender; -Z in glTF"
    root["variant"]="Static processing bay, no economy logic"
    objects=[root]
    for name,draw in (("Foundation",footing),("Crusher",processing),("Reservoirs",reservoirs),
                      ("Beacon",beacon),("Conveyor",unloading),("Services",services)):
        m=MeshBuilder("OreRefinery_"+name)
        draw(m)
        objects.append(m.finish(mats,root,Vector((0,0,0))))
    for i,(x,y) in enumerate(TANKS,1):
        m=MeshBuilder(f"OreRefinery_Glass_{i:02}")
        glass(m,x,y)
        pivot=Vector((x,y,1.901))
        obj=m.finish(mats,root,pivot)
        obj.location=pivot
        objects.append(obj)
    points=np.asarray([tuple(v.co+o.location) for o in objects[1:] for v in o.data.vertices])
    low,high=points.min(0),points.max(0)
    assert np.isfinite(points).all() and -1.37<low[2]<-1.33 and 6.06<high[2]<6.17
    assert max(abs(low[0]),abs(high[0]))<3.2 and max(abs(low[1]),abs(high[1]))<3.75
    root["dimensions_m"]=list(map(float,high-low))
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active=root
    assert bpy.ops.export_scene.gltf(filepath=str(output),export_format="GLB",use_selection=True,
        export_texcoords=True,export_normals=True,export_materials="EXPORT",export_animations=False,
        export_extras=True,export_yup=True,export_cameras=False,export_lights=False)=={"FINISHED"}
    data=output.read_bytes()
    magic,version,total,js_size,js_tag=struct.unpack_from("<4s4I",data)
    assert (magic,version,total,js_tag)==(b"glTF",2,len(data),0x4E4F534A)
    doc=json.loads(data[20:20+js_size])
    assert len(doc["meshes"])==8 and len(doc["materials"])==8
    assert all("bufferView" in img and "uri" not in img for img in doc["images"])
    assert all("uri" not in buf for buf in doc["buffers"])
    assert not doc.get("cameras") and "KHR_lights_punctual" not in doc.get("extensionsUsed",[])
    for mat in doc["materials"]:
        pbr=mat["pbrMetallicRoughness"]
        a,b=(doc["textures"][pbr[k]["index"]]["source"]
             for k in ("baseColorTexture","metallicRoughnessTexture"))
        assert a!=b,mat["name"]
    glass_material=[m for m in doc["materials"] if m.get("alphaMode")=="BLEND"]
    assert len(glass_material)==1 and glass_material[0]["name"]==PALETTE[GLASS][0]
    assert .30<glass_material[0]["pbrMetallicRoughness"]["baseColorFactor"][3]<.32
    assert not glass_material[0].get("doubleSided",False)
    assert sum("emissiveTexture" in m for m in doc["materials"])==1
    tris=sum(doc["accessors"][p["indices"]]["count"]//3
             for m in doc["meshes"] for p in m["primitives"])
    assert 10000<tris<46000 and len(data)<7_000_000,(tris,len(data))
    print(f"Ore Refinery: {high-low} m, {tris} triangles, {len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}")
    if save_blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(output_path("target/orerefinery-stage/orerefinery.blend",".blend")))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output",default="assets/rts/orerefinery.glb")
    parser.add_argument("--save-blend",action="store_true")
    args=parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    generate(output_path(args.output,".glb"),args.save_blend)
