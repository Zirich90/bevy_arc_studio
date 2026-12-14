"""Clean-room Epsilon Barracks, based on the official isometric image and cameo."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import struct
import sys

import bpy
from mathutils import Vector
from mathutils.geometry import tessellate_polygon
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_conyard import beam, bolts, box, flat_ring, pipe
from build_initiate import materials
from build_lasher import MeshBuilder, empty, lathe, loft, output_path, prism, rod

SEED = 215032
REFERENCE = "https://mentalomega.com/images/bld/epsbarracks.png"
DECK, GUNMETAL, BRASS, STEEL, VIOLET, CYAN, BLACK, INDIGO = range(8)
PALETTE = (
    ("Weathered olive service deck", (.371,.327,.222), .85, .09),
    ("Dark antique structural steel", (.296,.317,.295), .53, .54),
    ("Brass collars and frames", (.626,.453,.209), .41, .64),
    ("Brushed titanium sculpture", (.515,.541,.505), .47, .46),
    ("Epsilon violet coating", (.380,.190,.558), .46, .24),
    ("Cold blue optic light", (.203,.652,.913), .26, .13),
    ("Graphite insulation and seals", (.093,.117,.118), .72, .18),
    ("Deep indigo ceramic panels", (.202,.255,.540), .47, .20),
)

# z, half-width, centre y, rear depth, front depth. The profiles describe a
# tapered jaw, broad temples, and the high shaved crown of the metal effigy.
PROFILE = np.asarray([
    (.56,.39,-.29,.50,.50),(.70,.57,-.28,.56,.71),(.85,.67,-.28,.60,.78),
    (1.00,.753,-.29,.63,.82),(1.16,.777,-.29,.67,.78),(1.30,.84,-.30,.71,.75),
    (1.47,.88,-.30,.74,.76),(1.62,.94,-.30,.79,.80),(1.82,1.00,-.31,.85,.80),
    (2.08,1.047,-.33,.884,.84),(2.26,1.09,-.34,.902,.90),(2.45,1.102,-.35,.901,.93),
    (2.65,1.066,-.35,.876,.89),(2.84,.990,-.36,.816,.81),(3.02,.869,-.36,.733,.712),
    (3.19,.694,-.367,.602,.561),(3.32,.497,-.369,.465,.409),
    (3.42,.274,-.370,.281,.246),(3.48,.058,-.370,.074,.067),
])


def front_y(z, x):
    width, yc, _, depth = [np.interp(z,PROFILE[:,0],PROFILE[:,i]) for i in range(1,5)]
    front = math.sqrt(max(0.0,1-(x/width)**2))
    pos = abs(x)
    def bump(amp, xc, sx, zc, sz):
        return amp * math.exp(-((pos-xc)/sx)**2-((z-zc)/sz)**2)
    # Position the nose in front of recessed eyes, with strong cheek and chin planes.
    shape=bump(.300,.00,.185,1.79,.23)+bump(.121,.00,.122,2.08,.29)
    shape+=bump(.087,.130,.140,1.67,.108)+bump(.091,.472,.257,1.65,.21)
    shape+=bump(.085,.400,.324,2.250,.143)-bump(.129,.445,.301,2.056,.135)
    shape+=bump(.069,.000,.342,1.19,.093)+bump(.094,.000,.394,.897,.17)
    shape-=bump(.052,.377,.236,1.29,.126)
    return yc+depth*(front**.72)+shape*front


def silhouette(m):
    rings=[]
    sides=52
    rows=np.unique(np.concatenate((np.linspace(.56,3.48,58),PROFILE[:,0])))
    for z in rows:
        width,yc,back,_=[np.interp(z,PROFILE[:,0],PROFILE[:,i]) for i in range(1,5)]
        ring=[]
        for i in range(sides):
            angle=i*math.tau/sides
            x=width*math.sin(angle)
            y=front_y(z,x) if math.cos(angle)>=0 else yc+back*math.cos(angle)
            ring.append((x,y,z))
        rings.append(ring)
    n=len(rings)*sides
    vertices=[point for ring in rings for point in ring]
    faces=[tuple(reversed(range(sides)))]
    for i in range(len(rings)-1):
        for j in range(sides):
            k=(j+1)%sides
            faces.append((i*sides+j,i*sides+k,(i+1)*sides+k,(i+1)*sides+j))
    faces.append(tuple(range(n-sides,n)))
    m.add(vertices,faces,STEEL,smooth=True)
    # MeshBuilder preserves polygon topology through bmesh insertion; map by actual
    # vertex heights so the atlas tracks the jaw material after winding correction.
    for i,face in enumerate(m.faces):
        z=sum(m.vertices[j][2] for j in face)/len(face)
        if z<2.30:
            m.face_materials[i]=GUNMETAL
            m.uvs[i]=[(u-.50,v) for u,v in m.uvs[i]]


def relief(m, outline, depth, material, push=.015):
    # Subdivide the metal plates on the actual contour, so a wide plate does not
    # cut through the nose or cheeks when its silhouette bends around the effigy.
    loop=[Vector((x,z,0)) for x,z in outline]
    vertices,faces,known=[],[],{}

    def node(v):
        x,z=v.x,v.y
        key=(round(x,6),round(z,6))
        if key not in known:
            known[key]=len(vertices)
            vertices.append((x,front_y(z,x)+push,z))
        return known[key]

    for tri in tessellate_polygon([loop]):
        a,b,c=(loop[i] if isinstance(i,int) else i for i in tri)
        count=max(3,math.ceil(max((a-b).length,(a-c).length,(b-c).length)/.057))
        if (b-a).cross(c-a).z>0:
            b,c=c,b
        grid={}
        for i in range(count+1):
            for j in range(count-i+1):
                grid[i,j]=node(a+(b-a)*(i/count)+(c-a)*(j/count))
        for i in range(count):
            for j in range(count-i):
                faces.append((grid[i,j],grid[i+1,j],grid[i,j+1]))
                if i+j<count-1:
                    faces.append((grid[i+1,j],grid[i+1,j+1],grid[i,j+1]))
    # Use the lip depth to tuck the edge toward the effigy without leaving an air gap.
    for a,b in zip(loop,loop[1:]+loop[:1]):
        steps=max(1,math.ceil((b-a).length/.057))
        for i in range(steps):
            va,vb=a.lerp(b,i/steps),a.lerp(b,(i+1)/steps)
            ia,ib=node(va),node(vb)
            back=len(vertices)
            vertices.extend((v[0],v[1]-depth,v[2]) for v in (vertices[ia],vertices[ib]))
            faces.append((ib,ia,back,back+1))
    m.add(vertices,faces,material,smooth=True)


def face_trace(m, points, r, material, push=.009):
    where=[(x,front_y(z,x)+push,z) for x,z in points]
    pipe(m,where,r,material)


def face_trim(m):
    for side in (-1,1):
        def wing(points):
            return [(side*x,z) for x,z in points]
        relief(m,wing([(.127,2.095),(.279,2.219),(.532,2.264),(.815,2.215),
                     (.877,2.134),(.788,1.973),(.582,1.948),(.272,1.991)]),
               .038,BLACK,.028)
        relief(m,wing([(.178,2.107),(.316,2.211),(.569,2.263),(.811,2.208),
                     (.870,2.175),(.795,2.110),(.571,2.146),(.319,2.107)]),
               .068,GUNMETAL,.066)
        relief(m,wing([(.238,2.076),(.391,2.112),(.597,2.124),(.742,2.083),
                     (.639,2.031),(.424,2.020),(.295,2.033)]),
               .029,INDIGO,.057)
        relief(m,wing([(.289,2.068),(.433,2.092),(.607,2.101),(.691,2.076),
                     (.599,2.050),(.433,2.037),(.329,2.047)]),
               .021,CYAN,.070)
        relief(m,wing([(.185,1.578),(.291,1.693),(.461,1.806),(.724,1.865),
                     (.893,1.754),(.819,1.586),(.603,1.553),(.399,1.479)]),
               .035,STEEL,.023)
        relief(m,wing([(.189,1.108),(.421,1.278),(.552,1.466),(.742,1.514),
                     (.824,1.365),(.704,1.171),(.535,1.009),(.223,.877)]),
               .046,GUNMETAL,.023)
        face_trace(m,wing([(.054,1.614),(.112,1.606),(.177,1.619),(.223,1.646)]),.021,BLACK,.013)
        face_trace(m,wing([(.746,1.56),(.709,1.42),(.620,1.289),(.548,1.19)]),.016,BLACK,.021)
        face_trace(m,wing([(.232,2.37),(.265,2.54),(.311,2.70),(.362,2.82)]),.010,GUNMETAL)
        face_trace(m,wing([(.652,2.32),(.683,2.47),(.720,2.64),(.687,2.81)]),.010,GUNMETAL)
    # Broad angular mouth crease and protruding iron chin, not a smiling visor.
    mouth=[(-.415,1.246),(-.291,1.300),(-.130,1.292),(-.013,1.269),
           (.132,1.291),(.278,1.300),(.413,1.243)]
    face_trace(m,mouth,.022,BLACK,.018)
    relief(m,[(-.366,1.088),(-.269,1.174),(.263,1.174),(.366,1.088),
              (.263,.919),(-.268,.917)],.031,STEEL,.025)
    face_trace(m,[(-.323,1.194),(-.165,1.203),(0,1.184),(.158,1.202),(.320,1.193)],.009,STEEL,.021)
    for z,limit in ((2.47,.86),(2.68,.87),(2.91,.75),(3.11,.60)):
        xs=np.linspace(-limit,limit,17)
        face_trace(m,[(x,z+.042*(x/limit)**2) for x in xs],.010,GUNMETAL)
    # Scalp accents blend into the closed rear shell.
    for side in (-1,1):
        for z,x in ((2.43,.79),(2.56,.74),(2.71,.70),(2.83,.61)):
            box(m,(side*x,front_y(z,x)+.011,z),(.062,.021,.056),STEEL,.010)


def base(m):
    edge=[(-2.27,-2.16),(1.52,-2.16),(2.37,-1.80),(2.43,-.69),(2.29,-.22),
          (2.41,1.16),(1.93,2.16),(.86,2.33),(.44,2.14),(-.65,2.14),
          (-1.04,2.39),(-2.12,1.99),(-2.43,1.33),(-2.41,-1.65)]
    prism(m,edge,-1.05,.11,BLACK,.053)
    prism(m,[(x*.986,y*.979) for x,y in edge],.076,.221,DECK,.046)
    for x in (-1.78,-1.10,-.44,.275,.98,1.66):
        for y in (-1.64,-.96,-.28,.40,1.08,1.76):
            box(m,(x,y,.237),(.651,.652,.054),DECK if int((x+y)*4)%4 else GUNMETAL,.016)
    # Service entry and short forward stair beneath the effigy.
    box(m,(0,.627,.529),(1.342,.829,.581),GUNMETAL,.060)
    box(m,(0,1.016,.581),(.723,.072,.415),BLACK,.032)
    box(m,(0,1.052,.601),(.562,.062,.313),GUNMETAL,.022)
    for k in range(4):
        box(m,(0,1.089,.489+k*.065),(.517,.029,.018),BLACK,.007)
    for i in range(7):
        y=1.15+i*.132
        top=.764-i*.071
        box(m,(0,y,(top+.242)/2),(.923,.152,top-.242),BLACK,.015)
        box(m,(0,y+.031,top),(.927,.083,.034),STEEL,.008)
    for side in (-1,1):
        x=side*.477
        beam(m,(x,1.09,.786),(x,2.002,.322),.065,.074,BRASS,.011)
        box(m,(side*.450,1.023,.800),(.096,.109,.086),BRASS,.015)
        box(m,(side*.456,1.077,.805),(.056,.013,.035),CYAN,.007)
        for x2 in (side*.87,side*1.69):
            box(m,(x2,1.51,.269),(.519,.739,.034),STEEL,.009)
            for j in range(5):
                box(m,(x2,1.26+j*.108,.293),(.364,.046,.019),BLACK,.006)
        for x2,y in ((side*1.23,1.83),(side*1.95,-1.42)):
            lathe(m,(x2,y,.254),(0,0,1),[(0,.162),(.062,.187),(.234,.175),
                                         (.281,.160),(.329,.137)],GUNMETAL,24)
            flat_ring(m,x2,y,.479,.178,.141,BRASS)
        box(m,(side*1.56,1.825,.458),(.422,.363,.393),BLACK,.034)
        box(m,(side*1.56,1.825,.671),(.414,.350,.075),GUNMETAL,.023)
        lathe(m,(side*1.61,1.293,.279),(0,0,1),[(0,.12),(.081,.12),(.116,.079)],BRASS,18)
        lathe(m,(side*1.61,1.293,.358),(0,0,1),[(0,.088),(.038,.084),(.060,.064)],CYAN,18)
    bolts(m,[(x,y,.256) for x,y in [(-2.17,.83),(2.14,.87),(-1.77,1.38),
                                   (1.71,1.38),(-1.94,-1.44),(1.68,-1.77)]])




def buttresses(m):
    # Purple splayed flanks under the crown echo the three wedges in the sprite.
    for side in (-1,1):
        profile=[(side*.864,.266),(side*2.261,.266),(side*2.184,.433),
                 (side*1.830,.753),(side*1.550,1.196),(side*1.392,1.701),
                 (side*1.294,2.346),(side*1.055,2.535),(side*.956,2.379)]
        loft(m,[[(x,y,z) for x,z in profile] for y in (-1.385,-.77)],INDIGO,bevel=.034)
        for y in (-1.40,-.75):
            pipe(m,[(side*2.220,y,.292),(side*2.013,y,.546),(side*1.783,y,.831),
                    (side*1.572,y,1.179),(side*1.434,y,1.591),(side*1.311,y,2.311)],.051,BRASS)
        for i in range(7):
            z=.549+i*.205
            x=side*(2.018-.167*i+.012*i*i)
            box(m,(x,-.736,z),(.292,.087,.091),VIOLET,.018)
        box(m,(side*1.88,-.46,.477),(.589,.525,.440),GUNMETAL,.053)
        box(m,(side*1.90,-.175,.473),(.321,.043,.235),VIOLET,.018)
        for i in range(3):
            box(m,(side*(1.78+i*.111),-.146,.467),(.052,.015,.168),BLACK,.006)
    box(m,(0,-1.353,1.01),(1.860,1.150,1.51),GUNMETAL,.104)
    box(m,(0,-1.903,1.219),(1.563,.134,.647),BLACK,.053)
    for i in range(7):
        box(m,(0,-1.982,.959+i*.082),(1.46,.059,.028),STEEL,.008)
    box(m,(0,-1.42,.407),(2.304,1.467,.317),BLACK,.057)


def interpolate(points, resolution=5):
    v=[Vector(p) for p in points]
    result=[]
    for i in range(len(v)-1):
        a,b,c,d=v[max(0,i-1)],v[i],v[i+1],v[min(len(v)-1,i+2)]
        for k in range(resolution):
            t=k/resolution
            result.append(.5*((2*b)+(-a+c)*t+(2*a-5*b+4*c-d)*t*t+
                               (-a+3*b-3*c+d)*t*t*t))
    return result+[v[-1]]


def cabling(m):
    for side in (-1,1):
        def P(points):
            return [(side*x,y,z) for x,y,z in points]
        paths=[
            (P([(.73,-.29,3.094),(1.10,-.37,3.49),(1.51,-.47,3.37),
                (1.78,-.54,3.01),(1.84,-.58,2.47),(1.74,-.65,1.98),
                (1.46,-.82,1.56)]),.088),
            (P([(.947,-.035,2.684),(1.238,.038,2.96),(1.56,.029,2.82),
                (1.69,-.084,2.48),(1.58,-.178,2.16),(1.51,-.343,1.87),
                (1.598,-.464,1.324)]),.079),
            (P([(1.013,-.186,2.223),(1.221,.001,2.325),(1.408,.074,2.068),
                (1.400,.043,1.765),(1.296,.012,1.411),(1.090,.02,.830)]),.060),
        ]
        for points,r in paths:
            trace=interpolate(points)
            pipe(m,trace,r,BLACK)
            # Collars keyed to the sculptural ports. Cabling ends in physical sockets.
            for p,index in ((trace[0],1),(trace[-1],-2)):
                axis=(trace[index]-p).normalized()
                lathe(m,p,axis,[(0,r*1.44),(.065,r*1.60),(.137,r*1.34)],BRASS,18)
            for index in (len(trace)//2,3*len(trace)//4):
                p=trace[index]
                axis=(trace[index+1]-trace[index-1]).normalized()
                lathe(m,p,axis,[(-.048,r*1.21),(.037,r*1.21)],GUNMETAL,14)
        box(m,(side*1.596,-.46,1.29),(.407,.374,.584),GUNMETAL,.061)
        box(m,(side*1.093,.01,.746),(.342,.356,.349),BRASS,.031)
        box(m,(side*1.47,-.83,1.561),(.345,.384,.276),BRASS,.032)
    for x,y,z in ((-.39,-1.0,3.22),(.08,-1.088,3.30),(.54,-.974,3.17)):
        box(m,(x,y,z-.104),(.205,.240,.311),GUNMETAL,.028)
        trace=interpolate([(x,y,z),(x+.025,y-.026,z+.355),
                           (x+.077,y+.142,z+.427),(x+.108,y+.29,z+.263),
                           (x+.13,y+.25,z-.133)],6)
        pipe(m,trace,.067,BLACK)
        lathe(m,trace[0],(0,0,1),[(0,.094),(.084,.096),(.143,.079)],BRASS,16)
    box(m,(1.89,-1.46,.812),(.348,.361,.573),GUNMETAL,.038)
    lathe(m,(1.89,-1.46,1.077),(0,0,1),[(0,.131),(.089,.121),(.208,.094)],BRASS,20)
    rod(m,(1.89,-1.46,1.234),(1.89,-1.46,4.521),.027,BLACK,10)
    for h in (1.41,2.09,2.81,3.52):
        lathe(m,(1.89,-1.46,h),(0,0,1),[(0,.052),(.085,.052)],GUNMETAL,14)
    lathe(m,(1.89,-1.46,4.486),(0,0,1),[(0,.037),(.055,.032),(.072,.026)],CYAN,14)


def generate(output, save_blend):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    bpy.context.scene.unit_settings.system="METRIC"
    mats=materials(PALETTE,SEED,"EpsilonBarracks",{CYAN:1.32})
    root=empty("EpsilonBarracksModel")
    root["reference"]=REFERENCE
    root["forward"]="+Y in Blender; -Z in glTF"
    objects=[root]
    for name,func in (("Foundation",base),("Pylons",buttresses),("Effigy",silhouette),
                      ("FacialPlates",face_trim),("Cabling",cabling)):
        builder=MeshBuilder("Barracks_"+name)
        func(builder)
        objects.append(builder.finish(mats,root,Vector((0,0,0))))
    points=np.asarray([tuple(v.co) for o in objects[1:] for v in o.data.vertices])
    low,high=points.min(0),points.max(0)
    assert np.isfinite(points).all() and -1.08<low[2]<-1.02 and 4.5<high[2]<4.59
    assert max(abs(low[0]),abs(high[0]),abs(low[1]),abs(high[1]))<=2.5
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
    print(f"Barracks: {high-low} m, {tris} triangles, {len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}")
    if save_blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(output_path("target/barracks-stage/barracks.blend",".blend")))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output",default="assets/rts/barracks.glb")
    parser.add_argument("--save-blend",action="store_true")
    args=parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    generate(output_path(args.output,".glb"),args.save_blend)
