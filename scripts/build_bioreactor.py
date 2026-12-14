"""Clean-room Epsilon Bio Reactor with milky amber capsules and glass jackets."""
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
from build_conyard import beam, bolts, box, pipe
from build_initiate import materials
from build_lasher import MeshBuilder, empty, lathe, loft, output_path, prism

SEED = 641797
REFERENCE = "https://mentalomega.com/images/bld/epsbioreactor.png"
DECK, BRONZE, BRASS, STEEL, PURPLE, AMBER, COAL, GLASS = range(8)
PALETTE = (
    ("Weathered service deck", (.35,.307,.213), .84, .12),
    ("Oxidized bronze frames", (.422,.345,.217), .52, .45),
    ("Golden retaining hardware", (.694,.529,.263), .40, .56),
    ("Porcelain silver vessel shoulders", (.683,.723,.742), .41, .24),
    ("Epsilon violet insulation", (.402,.225,.559), .49, .18),
    ("Pale amber interior", (.83,.656,.321), .42, .02),
    ("Graphite pressure fittings", (.121,.145,.159), .65, .27),
    ("Tinted glass jackets", (.497,.657,.739), .20, .08),
)
ANGLES = [i*math.tau/5 for i in range(5)]
RADIUS = 1.353
CAPSULES = [(RADIUS*math.sin(t),RADIUS*math.cos(t),t) for t in ANGLES]


def rotate(theta,r,t,z):
    s,c=math.sin(theta),math.cos(theta)
    return (r*s+t*c,r*c-t*s,z)


def yaw(theta):
    return Matrix.Rotation(-theta,3,"Z")


def flat_ring(m,x,y,z,outer,inner,material):
    lathe(m,(x,y,z),(0,0,1),[(0,inner),(0,outer),(.026,outer),(.026,inner)],
          material,24,closed=True)


def footings(m):
    edge=[(-2.243,-2.128),(1.798,-2.128),(2.248,-1.801),(2.248,1.890),
          (1.901,2.253),(-1.844,2.253),(-2.254,1.891),(-2.254,-1.821)]
    prism(m,edge,-1.15,.079,COAL,.055)
    prism(m,[(x*.983,y*.983) for x,y in edge],.060,.224,DECK,.040)
    for x in (-1.686,-1.013,-.340,.333,1.006,1.679):
        for y in (-1.568,-.901,-.234,.433,1.10,1.767):
            box(m,(x,y,.232),(.637,.634,.049),DECK if (round((x+y)*1.6)%4) else BRONZE,.011)
    lathe(m,(0,0,.225),(0,0,1),[(0,1.112),(.079,1.112),(.133,1.025)],COAL,40)
    flat_ring(m,0,0,.347,1.047,.961,BRASS)
    for x,y in ((1.94,1.75),(-1.94,1.74),(1.93,-1.61),(-1.94,-1.60)):
        box(m,(x,y,.299),(.252,.264,.100),COAL,.021)
        box(m,(x,y,.351),(.184,.190,.034),BRASS,.011)
        bolts(m,[(x-.052,y,.371),(x+.052,y,.371)],r=.025)
    for x,y in ((-1.88,.605),(1.89,.603),(1.06,-1.826)):
        box(m,(x,y,.418),(.429,.364,.327),COAL,.028)
        box(m,(x,y,.590),(.358,.296,.062),BRONZE,.015)
        box(m,(x,y+.185,.447),(.202,.035,.072),PURPLE,.009)
        for dx in (-.059,.059):
            box(m,(x+dx,y+.209,.448),(.035,.014,.051),AMBER,.004)
    for side in (-1,1):
        x=side*.908
        box(m,(x,1.99,.269),(.586,.169,.042),BRONZE,.008)
        for i in range(4):
            box(m,(x-.192+i*.127,1.99,.299),(.053,.144,.018),BRASS,.006,
                Matrix.Rotation(.24*side,3,"Z"))


def supports(m):
    # Gold flared legs and purple panels connect the heavy pod collars to the pad.
    for t in ANGLES:
        profile=[(2.162,.268),(2.010,.306),(1.758,.419),(1.546,.650),
                 (1.362,.944),(1.233,1.357),(1.055,1.548),(.799,1.459),
                 (.916,1.064),(1.057,.753),(1.196,.482),(1.326,.282)]
        loft(m,[[rotate(t,r,dx,z) for r,z in profile] for dx in (-.207,.207)],
             BRONZE,bevel=.028)
        for side in (-1,1):
            pipe(m,[rotate(t,r,side*.214,z) for r,z in (
                (2.15,.285),(1.933,.355),(1.708,.478),(1.518,.705),
                (1.364,.978),(1.222,1.343))],.044,BRASS)
        p=[(1.746,.460),(1.518,.710),(1.348,1.075),(1.229,1.335),
           (1.063,1.273),(1.179,1.002),(1.365,.634)]
        loft(m,[[rotate(t,r,d,z+.031) for r,z in p] for d in (-.149,.149)],PURPLE,bevel=.017)
        for r,z in ((1.335,1.104),(1.465,.806),(1.606,.591)):
            box(m,rotate(t,r,0,z+.03),(.292,.075,.050),COAL,.009,yaw(t))
        box(m,rotate(t,1.932,0,.341),(.478,.297,.123),BRASS,.019,yaw(t))
        box(m,rotate(t,1.930,0,.409),(.286,.161,.034),BRONZE,.009,yaw(t))
        beam(m,rotate(t,.463,0,.583),rotate(t,1.399,0,1.584),.182,.194,COAL,.022)
        pipe(m,[rotate(t,.566,.18,.359),rotate(t,.769,.180,.542),rotate(t,1.028,.18,.843),
                rotate(t,1.071,.18,1.153),rotate(t,1.157,.18,1.562)],.057,COAL)


def mast(m):
    o=(0,0,0)
    lathe(m,o,(0,0,1),[(.249,.736),(.342,.736),(.463,.631),
        (.891,.566),(1.382,.552),(1.489,.688),(1.616,.687),(1.708,.565),
        (2.192,.518),(2.806,.506),(3.341,.527),(3.644,.494),(3.742,.406)],COAL,40)
    for h,r in ((.351,.746),(1.463,.692),(1.627,.678),(3.591,.541),(3.738,.421)):
        flat_ring(m,0,0,h,r,r-.080,BRASS)
    for t in ANGLES:
        path=[rotate(t,.455,.0,3.704),rotate(t,.681,.0,3.681),
              rotate(t,.962,.0,3.519),rotate(t,1.176,.0,3.404),
              rotate(t,1.316,.0,3.392)]
        pipe(m,path,.077,BRONZE)
        for shift in (-.141,.141):
            pipe(m,[rotate(t,.352,shift,3.458),rotate(t,.532,shift,3.595),
                    rotate(t,.731,shift,3.615),rotate(t,.943,shift,3.470),
                    rotate(t,1.095,shift,3.334),rotate(t,1.272,shift,3.328)],.036,COAL)
        box(m,rotate(t,.443,.0,3.856),(.225,.283,.195),STEEL,.028,yaw(t))
        box(m,rotate(t,.568,.0,3.866),(.119,.048,.093),AMBER,.009,yaw(t))
        for z in (1.758,1.969,2.176):
            box(m,rotate(t,.537,.0,z),(.207,.074,.053),BRASS,.008,yaw(t))
    lathe(m,o,(0,0,1),[(3.714,.421),(3.826,.480),(3.939,.465),
        (4.033,.356),(4.121,.336)],COAL,32)
    flat_ring(m,0,0,3.938,.487,.353,STEEL)
    flat_ring(m,0,0,4.083,.373,.289,BRASS)
    lathe(m,o,(0,0,1),[(4.094,.299),(4.171,.306),(4.216,.274),
        (4.291,.274),(4.336,.295),(4.396,.295),(4.440,.269),(4.515,.269),
        (4.558,.293),(4.616,.293),(4.670,.276),(4.756,.279),(4.807,.312)],PURPLE,36)
    flat_ring(m,0,0,4.798,.339,.261,COAL)
    lathe(m,o,(0,0,1),[(4.810,.329),(4.881,.330),(4.983,.285),
                       (5.060,.199),(5.103,.108),(5.118,.040)],BRASS,36)
    lathe(m,o,(0,0,1),[(5.116,.042),(5.139,.037)],STEEL,18)
    for i in range(8):
        t=i*math.tau/8
        bolts(m,[rotate(t,.427,0,3.978)],material=BRASS,r=.032)


def pods(m):
    for x,y,t in CAPSULES:
        lathe(m,(x,y,0),(0,0,1),[(1.203,.257),(1.285,.317),(1.465,.338),
              (1.523,.495),(1.597,.542),(1.798,.571),(1.892,.571)],COAL,36)
        flat_ring(m,x,y,1.558,.527,.466,BRONZE)
        flat_ring(m,x,y,1.742,.587,.520,BRASS)
        flat_ring(m,x,y,1.886,.592,.532,STEEL)
        for i in range(14):
            angle=i*math.tau/14
            dx,dy=.546*math.cos(angle),.546*math.sin(angle)
            box(m,(x+dx,y+dy,1.702),(.111,.110,.205),BRONZE,.010,Matrix.Rotation(angle,3,"Z"))
            if i%2==0:
                box(m,(x+dx*1.058,y+dy*1.058,1.747),(.036,.047,.070),BRASS,.006,
                    Matrix.Rotation(angle,3,"Z"))
        lathe(m,(x,y,0),(0,0,1),[(2.863,.555),(2.963,.555),(3.069,.546),(3.192,.498),
                                (3.281,.407),(3.340,.307),(3.350,.208)],STEEL,40)
        flat_ring(m,x,y,2.851,.557,.503,BRONZE)
        flat_ring(m,x,y,3.323,.318,.231,COAL)
        lathe(m,(x,y,0),(0,0,1),[(3.344,.255),(3.404,.249),(3.469,.206),
                                (3.521,.137),(3.556,.066)],BRASS,28)
        box(m,(x,y,3.593),(.154,.142,.125),COAL,.021,yaw(t))
        box(m,rotate(t,RADIUS+.051,0,3.637),(.062,.041,.045),AMBER,.009,yaw(t))
        for delta in (-.68,.68):
            theta=t+delta
            bends=[(x+.477*math.sin(theta),y+.477*math.cos(theta),2.997),
                   (x+.503*math.sin(theta),y+.503*math.cos(theta),3.052),
                   (x+.492*math.sin(theta),y+.492*math.cos(theta),3.129)]
            pipe(m,bends,.025,BRASS)
        for shift in (-.339,.339):
            pipe(m,[rotate(t,RADIUS-.143,shift,1.504),rotate(t,RADIUS-.229,shift,1.445),
                    rotate(t,RADIUS-.438,shift,1.434),rotate(t,RADIUS-.55,shift,1.535)],.063,COAL)
        # Vertical small metering rail sits on the glass edge, leaving the interior visible.
        x1,y1,_=rotate(t,RADIUS+.358,.365,0)
        beam(m,(x1,y1,1.889),(x1,y1,2.846),.053,.057,BRASS,.009)
        for j in range(4):
            x2,y2,z=rotate(t,RADIUS+.376,.366,2.04+j*.176)
            box(m,(x2,y2,z),(.067,.043,.026),BRASS,.004,yaw(t))


def contents(m):
    for x,y,t in CAPSULES:
        # Short internal volume and a raised meniscus, visible through the open upper window.
        lathe(m,(x,y,0),(0,0,1),[(1.876,.402),(1.924,.451),(2.025,.483),
                                (2.491,.483),(2.529,.459),(2.543,.407)],AMBER,44)
        flat_ring(m,x,y,2.515,.489,.448,BRASS)
        for s in (-1,1):
            a=rotate(t,RADIUS-.280,s*.191,2.450)
            b=rotate(t,RADIUS-.280,s*.191,2.836)
            beam(m,a,b,.054,.051,STEEL,.010)
        for i in range(5):
            # Floating particles are stylized light markers, not dynamic occupants.
            theta=i*math.tau*.618+t
            u=.163+.026*((i+1)%3)
            at=(x+u*math.cos(theta),y+u*math.sin(theta),2.583+i*.038)
            lathe(m,at,(0,0,1),[(-.018,.008),(-.008,.019),(.010,.017),(.020,.004)],AMBER,10)


def glass(m, x, y):
    lathe(m,(x,y,0),(0,0,1),[(1.896,.526),(1.987,.553),(2.172,.557),
        (2.705,.557),(2.843,.545),(2.897,.521)],GLASS,44)


def generate(output, save_blend):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    bpy.context.scene.unit_settings.system="METRIC"
    mats=materials(PALETTE,SEED,"EpsilonBioReactor",{AMBER:.24})
    mats[GLASS].node_tree.nodes.get("Principled BSDF").inputs["Alpha"].default_value=.36
    mats[GLASS].use_backface_culling=True
    root=empty("EpsilonBioReactorModel")
    root["reference"]=REFERENCE
    root["variant"]="Closed idle assembly, no occupant state"
    root["forward"]="+Y in Blender; -Z in glTF"
    objects=[root]
    for name,draw in (("Foundation",footings),("Supports",supports),("Mast",mast),
                      ("PodFrames",pods),("Contents",contents)):
        m=MeshBuilder("BioReactor_"+name)
        draw(m)
        objects.append(m.finish(mats,root,Vector((0,0,0))))
    for n,(x,y,t) in enumerate(CAPSULES,1):
        m=MeshBuilder(f"BioReactor_Glass_{n:02}")
        glass(m,x,y)
        pivot=Vector((x,y,2.397))
        obj=m.finish(mats,root,pivot)
        obj.location=pivot # individual centers for transparent sorting
        objects.append(obj)
    points=np.asarray([tuple(v.co+o.location) for o in objects[1:] for v in o.data.vertices])
    low,high=points.min(0),points.max(0)
    assert np.isfinite(points).all() and -1.18<low[2]<-1.12 and 5.1<high[2]<5.15
    assert max(abs(low[0]),abs(high[0]),abs(low[1]),abs(high[1]))<=2.35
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
    assert len(doc["meshes"])==10 and len(doc["materials"])==8
    assert all("bufferView" in img and "uri" not in img for img in doc["images"])
    assert all("uri" not in buf for buf in doc["buffers"])
    assert not doc.get("cameras") and "KHR_lights_punctual" not in doc.get("extensionsUsed",[])
    for mat in doc["materials"]:
        pbr=mat["pbrMetallicRoughness"]
        a,b=(doc["textures"][pbr[k]["index"]]["source"]
             for k in ("baseColorTexture","metallicRoughnessTexture"))
        assert a!=b,mat["name"]
    transparent=[m for m in doc["materials"] if m.get("alphaMode")=="BLEND"]
    assert len(transparent)==1 and transparent[0]["name"]==PALETTE[GLASS][0]
    assert .34 < transparent[0]["pbrMetallicRoughness"]["baseColorFactor"][3] < .38
    assert not transparent[0].get("doubleSided",False)
    assert sum("emissiveTexture" in m for m in doc["materials"])==1
    tris=sum(doc["accessors"][p["indices"]]["count"]//3
             for m in doc["meshes"] for p in m["primitives"])
    assert 8000<tris<44000 and len(data)<7_000_000,(tris,len(data))
    print(f"Bio Reactor: {high-low} m, {tris} triangles, {len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}")
    if save_blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(output_path("target/bioreactor-stage/bioreactor.blend",".blend")))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output",default="assets/rts/bioreactor.glb")
    parser.add_argument("--save-blend",action="store_true")
    args=parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    generate(output_path(args.output,".glb"),args.save_blend)
