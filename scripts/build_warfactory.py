"""Clean-room Epsilon War Factory from the official Mental Omega isometric artwork."""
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
from build_conyard import beam, bolts, box, flat_ring, pipe
from build_initiate import materials
from build_lasher import MeshBuilder, empty, lathe, loft, output_path, prism, rod

SEED = 444592
REFERENCE = "https://mentalomega.com/images/bld/epswarfactory.png"
DECK, BRONZE, BRASS, STEEL, VIOLET, LIGHT, COAL, INK = range(8)
PALETTE = (
    ("Weathered oxide service deck", (.354,.314,.226), .84, .08),
    ("Olive-bronze structural armor", (.405,.336,.219), .53, .49),
    ("Golden fascia and channel rails", (.686,.517,.227), .40, .62),
    ("Pale machined shell and ramp", (.638,.656,.617), .46, .46),
    ("Epsilon violet enamel", (.367,.175,.526), .47, .22),
    ("Cool inspection lights", (.448,.744,.877), .26, .14),
    ("Dark graphite ribs and liners", (.128,.151,.154), .70, .24),
    ("Recessed violet mechanical trim", (.169,.146,.290), .70, .13),
)
SPRING = 1.535


def arch(m,y0,y1,rise,radius,wall,mat,a=0.,b=math.pi):
    angles=np.linspace(a,b,23)
    outer=[(radius*math.cos(t),SPRING+rise*math.sin(t)) for t in angles]
    inner=[((radius-wall)*math.cos(t),SPRING+(rise-wall)*math.sin(t)) for t in reversed(angles)]
    loft(m,[[(x,y,z) for x,z in outer+inner] for y in (y0,y1)],mat,smooth=True)


def apron(m):
    outline=[(-2.47,-3.3),(1.66,-3.30),(2.40,-3.09),(2.74,-2.46),
             (2.57,-1.47),(2.67,-.91),(2.53,.58),(2.77,1.21),(2.77,2.55),
             (2.36,3.03),(1.69,3.12),(1.22,3.47),(-1.62,3.47),
             (-1.86,3.09),(-2.60,2.96),(-2.79,2.46),(-2.79,-2.80)]
    prism(m,outline,-1.26,.084,COAL,.062)
    prism(m,[(x*.986,y*.986) for x,y in outline],.052,.211,DECK,.042)
    for side in (-1,1):
        for i in range(7):
            y=-2.63+i*.81
            x=side*(2.214-.097*max(0,i-3))
            box(m,(x,y,.233),(.791,.772,.059),DECK if i%3 else BRONZE,.015)
            if i in (0,3,6):
                box(m,(x+side*.342,y,.265),(.074,.188,.037),BRASS,.010)
    for y in (-2.94,-2.23,-1.52,-.81,-.10,.61,1.32):
        box(m,(0,y,.239),(3.408,.675,.062),COAL if y<1.0 else DECK,.016)
    for x in (-1.103,-.553,0,.553,1.103):
        tongue=[(x-.26,2.28,.329),(x+.26,2.28,.329),(x+.26,3.40,.237),(x-.26,3.40,.237)]
        loft(m,[[(X,Y,Z-.051) for X,Y,Z in tongue],tongue],STEEL,bevel=.018)
    for side in (-1,1):
        x=side*1.34
        beam(m,(x,2.20,.341),(x,3.33,.255),.113,.085,COAL,.013)
        for y in (2.34,2.68,3.01):
            box(m,(side*1.306,y,.343-(y-2.34)*.079),(.078,.119,.010),BRASS,.005)
    bolts(m,[(x,y,.268) for x,y in (
        (-2.61,-2.75),(2.52,-2.42),(-2.57,.53),(2.60,1.52),(-2.46,2.56),
        (2.32,2.68),(-1.32,2.87),(1.32,2.87),(-1.37,-3.07),(1.39,-3.08))])


def shell(m):
    # Short bays are separate plates over one dark continuous vault.
    arch(m,-2.72,.97,1.040,1.675,.108,COAL)
    for i,(a,b) in enumerate(zip((-2.65,-2.02,-1.34,-.66,.02,.67),
                                (-2.06,-1.39,-.711,-.026,.620,.966))):
        arch(m,a,b,1.085,1.625,.116,STEEL)
        arch(m,b-.048,b-.006,1.106,1.635,.034,COAL)
        for side in (-1,1):
            for r in (.624,1.078,1.413):
                z=SPRING+1.10*math.sqrt(1-(r/1.65)**2)
                x=side*r
                box(m,(x,b-.096,z+.021),(.118,.151,.068),COAL,.017)
                bolts(m,[(x,b-.120,z+.057)],material=BRONZE,r=.028)
    arch(m,-2.741,-2.536,1.172,1.737,.170,BRONZE)
    arch(m,-2.755,-2.697,1.201,1.779,.058,BRASS)
    for side in (-1,1):
        x=side*1.577
        box(m,(x,-.823,.965),(.316,3.725,1.421),BRONZE,.067)
        box(m,(x,-.800,.331),(.633,3.829,.152),COAL,.036)
        box(m,(side*1.750,-.808,1.430),(.149,3.586,.249),COAL,.030)
        box(m,(side*1.822,-.806,1.537),(.077,3.548,.071),STEEL,.013)
        box(m,(side*1.837,-.801,1.286),(.114,3.427,.080),BRASS,.014)
        for y in (-2.20,-1.48,-.760,-.04,.682):
            box(m,(side*1.727,y,.787),(.124,.574,.507),INK,.029)
            box(m,(side*1.799,y,.800),(.050,.509,.434),VIOLET,.024)
            for j in range(3):
                box(m,(side*1.835,y+(j-1)*.107,.804),(.043,.048,.272),BRONZE,.008)
        pipe(m,[(side*1.883,-2.374,.679),(side*1.909,-2.081,.678),
                (side*1.950,-1.973,.502),(side*1.965,.61,.502),
                (side*1.893,.92,.584)],.060,COAL)
        for y in (-2.05,-1.38,-.721,-.05,.619):
            box(m,(side*1.967,y,.513),(.178,.149,.151),BRASS,.020)
    # An elevated central spine, panel latches and ventilator housings.
    box(m,(0,-.94,2.640),(.238,3.692,.141),COAL,.040)
    box(m,(0,-.943,2.725),(.134,3.460,.061),COAL,.015)
    for i,y in enumerate((-2.344,-1.660,-.961,-.263,.452)):
        box(m,(0,y,2.781),(.304,.395,.109),STEEL,.027)
        box(m,(0,y,2.842),(.173,.261,.031),COAL,.009)
        for j in range(4):
            box(m,(0,y-.097+.064*j,2.864),(.164,.023,.022),BRONZE,.005)
        if i in (0,4):
            box(m,(0,y+.180,2.803),(.163,.123,.037),VIOLET,.008)
    for side in (-1,1):
        x=side*.988
        for y in (-2.14,-1.09,-.03):
            box(m,(x,y,2.400),(.254,.321,.112),BRONZE,.021)
            box(m,(x,y,2.456),(.162,.233,.039),COAL,.015)
            for z in (y-.077,y,y+.077):
                box(m,(x,z,2.480),(.144,.025,.014),COAL,.006)




def portal(m):
    # Near-black hood is recessed from the pale descending roller shutter.
    arch(m,.84,1.116,1.125,1.596,.154,COAL)
    arch(m,.955,1.203,1.167,1.661,.119,BRONZE)
    arch(m,1.102,1.243,1.196,1.696,.073,VIOLET,.105,math.pi-.105)
    arch(m,1.196,1.255,1.207,1.714,.028,BRASS,.10,math.pi-.10)
    angles=np.linspace(0,math.pi,22)
    hood=[(-1.4,1.230),(1.4,1.230)]+[(1.4*math.cos(t),SPRING+.932*math.sin(t)) for t in angles]
    loft(m,[[(x,Y,z) for x,z in hood] for Y in (.843,.934)],COAL)
    for i in range(11):
        y=1.066+i*.125
        z=1.674-i*.124-.002*i*i
        xsize=2.356+.014*i
        rocking=Matrix.Rotation(-.64,3,"X")
        box(m,(0,y,z),(xsize,.153,.093),COAL,.014,rocking)
        box(m,(0,y+.012,z+.034),(xsize*.976,.144,.050),STEEL,.013,rocking)
    box(m,(0,2.395,.325),(2.775,.208,.133),BRONZE,.023)
    for side in (-1,1):
        x=side*1.519
        box(m,(x,1.106,1.612),(.273,.306,1.545),COAL,.043)
        box(m,(x,1.267,1.577),(.184,.043,.252),COAL,.021)
        box(m,(x,1.292,1.575),(.095,.018,.179),LIGHT,.012)
        path=[(side*1.580,.858,2.595),(side*1.599,1.095,2.212),
              (side*1.649,1.219,1.702),(side*1.768,1.449,1.100),
              (side*1.910,1.798,.659),(side*2.033,2.220,.355),
              (side*2.074,2.448,.309)]
        # Splayed channel buttresses frame the front and leave the ramp visible.
        a=[(x-side*.149,y,z+.090) for x,y,z in path]
        b=[(x+side*.126,y,z+.074) for x,y,z in path]
        rings=[[(xa,y,za),(xb,y,zb),(xb,y-.168,zb-.183),(xa,y-.168,za-.183)]
               for (xa,y,za),(xb,_,zb) in zip(a,b)]
        loft(m,rings,COAL,bevel=.023)
        pipe(m,a,.037,BRASS)
        pipe(m,b,.048,BRASS)
        for i in range(len(path)-1):
            x,y,z=(Vector(path[i])+Vector(path[i+1]))*.5
            box(m,(x,y-.018,z+.113),(.226,.103,.054),BRONZE,.011)
        box(m,(side*1.566,.818,2.580),(.242,.284,.239),COAL,.036)
        box(m,(side*1.576,.958,2.602),(.151,.045,.102),INK,.014)
        box(m,(side*2.088,2.388,.315),(.283,.193,.110),BRASS,.019)




def towers(m):
    for side in (-1,1):
        x=side*1.66
        # Gold, recurved rear frames terminate in violet fins and cage the headstock.
        side_outline=[(-2.993,.247),(-2.771,.262),(-2.603,.579),(-2.419,1.076),
                      (-2.339,1.627),(-2.336,2.296),(-2.373,2.938),(-2.527,3.439),
                      (-2.744,3.544),(-2.770,3.237),(-2.612,2.769),(-2.581,2.244),
                      (-2.605,1.527),(-2.773,.825),(-3.111,.328)]
        loft(m,[[(xx,y,z) for y,z in side_outline] for xx in (x-.167,x+.167)],
             BRONZE,bevel=.039)
        pipe(m,[(x+side*.176,-2.983,.290),(x+side*.176,-2.743,.709),
                (x+side*.177,-2.564,1.328),(x+side*.180,-2.498,2.081),
                (x+side*.180,-2.506,2.720),(x+side*.173,-2.665,3.456)],.049,BRASS)
        for z,y in ((.46,-2.882),(.76,-2.766),(1.04,-2.646),(1.32,-2.587),
                    (1.63,-2.532),(1.99,-2.493),(2.26,-2.486)):
            box(m,(x,y+.096,z),(.292,.060,.137),COAL,.014)
        outline=[(x-side*.214,2.572),(x+side*.050,2.628),(x+side*.121,3.739),
                 (x-side*.153,3.845),(x-side*.434,3.573),(x-side*.369,3.001)]
        loft(m,[[(X,y,Z) for X,Z in outline] for y in (-2.758,-2.537)],VIOLET,bevel=.027)
        for i in range(len(outline)):
            u,z=outline[i]
            v,w=outline[(i+1)%len(outline)]
            beam(m,(u,-2.529,z),(v,-2.529,w),.056,.047,BRASS,.011)
        x0=side*2.207
        pipe(m,[(x0,-2.72,.305),(x0,-2.73,.727),(x0,-2.629,1.014),
                (x0,-2.437,1.139),(x0,-2.190,1.221),(x0,-2.064,1.542),
                (x0,-2.141,1.959),(side*1.80,-2.365,2.227)],.068,BRASS)
        box(m,(x0,-2.61,.479),(.271,.264,.348),BRONZE,.033)
    # Back crown yoke and silver central communications cap.
    for side in (-1,1):
        a=(side*1.518,-2.635,3.303)
        b=(side*.831,-2.582,2.949)
        c=(side*.159,-2.505,2.867)
        beam(m,a,b,.213,.161,BRASS,.027)
        beam(m,b,c,.250,.168,BRASS,.027)
    lathe(m,(0,-2.559,2.726),(0,0,1),[(0,.375),(.122,.371),(.213,.288),
                                      (.449,.214),(.588,.214)],COAL,28)
    lathe(m,(0,-2.559,3.276),(0,0,1),[(0,.283),(.083,.305),(.193,.287),
                                      (.251,.228),(.263,.185)],STEEL,30)
    flat_ring(m,0,-2.559,3.299,.302,.229,BRASS)
    for x,y,h in ((-.186,-2.685,4.672),(.172,-2.670,4.428),(1.58,-2.777,4.117)):
        rod(m,(x,y,3.42),(x,y,h),.029,COAL,12)
        for z in (3.58,3.79):
            lathe(m,(x,y,z),(0,0,1),[(0,.052),(.066,.052)],BRASS,12)
        lathe(m,(x,y,h-.025),(0,0,1),[(0,.037),(.070,.033)],LIGHT,12)


def services(m):
    for x,y,r in [(-2.36,-1.22,.212),(2.23,-1.12,.195),(-2.37,2.32,.218),
                  (2.58,2.48,.196),(-2.416,.382,.222),(2.20,1.725,.177)]:
        lathe(m,(x,y,.262),(0,0,1),[(0,r*.79),(.045,r),(.367,r),
                                       (.417,r*.84),(.497,r*.82)],BRONZE,22)
        flat_ring(m,x,y,.400,r*1.025,r*.825,COAL)
        lathe(m,(x,y,.706),(0,0,1),[(0,r*.935),(.053,r*.922),(.068,r*.85)],BRASS,20)
    for x,y in ((-2.28,-2.10),(-2.54,1.66),(2.43,1.07),(2.20,2.71),(1.981,-2.948)):
        box(m,(x,y,.472),(.432,.376,.395),COAL,.046)
        box(m,(x,y,.686),(.378,.320,.084),COAL,.027)
        box(m,(x,y+.187,.534),(.161,.022,.077),BRONZE,.011)
    for x,y in ((-1.91,.58),(1.977,.663),(-1.86,-.99),(1.911,-2.35)):
        box(m,(x,y,.287),(.320,.398,.053),COAL,.010)
        for j in range(5):
            box(m,(x,y-.13+j*.065,.324),(.267,.024,.014),STEEL,.005)
        lathe(m,(x,y+.284,.257),(0,0,1),[(0,.126),(.077,.110),(.117,.072)],BRONZE,14)
        lathe(m,(x,y+.284,.344),(0,0,1),[(0,.078),(.030,.070)],LIGHT,14)


def generate(output, save_blend):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    bpy.context.scene.unit_settings.system="METRIC"
    mats=materials(PALETTE,SEED,"EpsilonWarFactory",{LIGHT:.65})
    root=empty("EpsilonWarFactoryModel")
    root["reference"]=REFERENCE
    root["forward"]="+Y in Blender; -Z in glTF"
    objects=[root]
    for name,func in (("Foundation",apron),("Vault",shell),("Portal",portal),
                      ("RearFrames",towers),("Services",services)):
        m=MeshBuilder("WarFactory_"+name)
        func(m)
        objects.append(m.finish(mats,root,Vector((0,0,0))))
    points=np.asarray([tuple(v.co) for o in objects[1:] for v in o.data.vertices])
    low,high=points.min(0),points.max(0)
    assert np.isfinite(points).all() and -1.29<low[2]<-1.23 and 4.65<high[2]<4.73
    assert max(abs(low[0]),abs(high[0]))<=2.85 and max(abs(low[1]),abs(high[1]))<=3.5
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
    assert len(doc["meshes"])==5 and len(doc["materials"])==8
    assert all("bufferView" in img and "uri" not in img for img in doc["images"])
    assert all("uri" not in buf for buf in doc["buffers"])
    assert not doc.get("cameras") and "KHR_lights_punctual" not in doc.get("extensionsUsed",[])
    for mat in doc["materials"]:
        pbr=mat["pbrMetallicRoughness"]
        a,b=(doc["textures"][pbr[key]["index"]]["source"]
             for key in ("baseColorTexture","metallicRoughnessTexture"))
        assert a!=b,mat["name"]
    assert sum("emissiveTexture" in m for m in doc["materials"])==1
    tris=sum(doc["accessors"][p["indices"]]["count"]//3
             for m in doc["meshes"] for p in m["primitives"])
    assert 8000<tris<39000 and len(data)<7_000_000,(tris,len(data))
    print(f"War Factory: {high-low} m, {tris} triangles, {len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}")
    if save_blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(output_path("target/warfactory-stage/warfactory.blend",".blend")))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output",default="assets/rts/warfactory.glb")
    parser.add_argument("--save-blend",action="store_true")
    args=parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    generate(output_path(args.output,".glb"),args.save_blend)
