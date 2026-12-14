"""Build a clean-room Epsilon Initiate from the official silhouette and cameo."""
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
from build_lasher import MeshBuilder, box, empty, loft, output_path, packed_image, rod

SEED = 604233
REFERENCE = "https://mentalomega.com/index.php?page=epsilon_infantry"
CLOTH, ARMOR, CAST, SKIN, TRIM, OPTIC, BOOT, GLOVE = range(8)
SURFACES = (
    ("Graphite violet combat fabric", (.121, .105, .148), .91, 0.0),
    ("Pearl grey flak composite", (.54, .56, .58), .55, .27),
    ("Dark anodized attachments", (.225, .257, .286), .37, .70),
    ("Warm skin", (.54, .34, .235), .67, 0.0),
    ("Epsilon violet insignia", (.35, .155, .47), .49, .16),
    ("Blue optic glass", (.11, .67, .91), .24, .18),
    ("Graphite boot rubber", (.073, .062, .083), .87, 0.0),
    ("Black knuckle leather", (.143, .13, .155), .68, 0.0),
)


def materials(surfaces=SURFACES, seed=SEED, prefix="Initiate", emission=None):
    emission = {OPTIC: .58} if emission is None else emission
    n = 384
    base = np.ones((2*n, 4*n, 4), dtype=np.float32)
    mr = np.ones_like(base)
    u, v = np.meshgrid(np.arange(n), np.arange(n))
    rng = np.random.default_rng(seed)
    for index, (name, rgb, rough, metal) in enumerate(surfaces):
        noise = rng.normal(0, 1, u.shape)
        broad = np.sin(u*.019 + np.sin(v*.017)*2.4) * np.cos(v*.024)
        weave = np.sin(u*math.tau/5) * np.sin(v*math.tau/5)
        varied = noise*.010 + broad*.040
        if index in (CLOTH, GLOVE):
            varied += weave*.115
        if index in (ARMOR, CAST):
            varied += np.sin(v*1.35+np.sin(u*.014)*.42)*.024
            for _ in range(30):
                x, y = rng.integers(8, n-35, 2)
                length = int(rng.integers(5, 29))
                varied[y, x:x+length] += np.sin(np.linspace(0, math.pi, length))*.19
        if index in emission:
            varied = .13 * np.cos(v*.021) + .025*noise
        row, col = divmod(index, 4)
        patch = np.s_[row*n:(row+1)*n, col*n:(col+1)*n]
        base[patch][..., :3] = np.clip(np.asarray(rgb)[None, None, :] * (1+varied[..., None]), 0, 1)
        mr[patch][..., 1] = np.clip(rough + varied*.25, .11, .99)
        mr[patch][..., 2] = np.clip(metal + varied * (.26 if metal else 0), 0, 1)
    color = packed_image(f"{prefix}_BaseColor", base, "sRGB")
    surface = packed_image(f"{prefix}_MetallicRoughness", mr, "Non-Color")
    result = []
    for index, (name, rgb, _, _) in enumerate(surfaces):
        m = bpy.data.materials.new(name)
        m.diffuse_color = (*rgb, 1.0)
        m.use_nodes = True
        nodes, links = m.node_tree.nodes, m.node_tree.links
        shader = nodes.get("Principled BSDF")
        bc, orm = [nodes.new("ShaderNodeTexImage") for _ in range(2)]
        bc.image, orm.image = color, surface
        channel = nodes.new("ShaderNodeSeparateColor")
        links.new(bc.outputs["Color"], shader.inputs["Base Color"])
        links.new(orm.outputs["Color"], channel.inputs["Color"])
        links.new(channel.outputs["Green"], shader.inputs["Roughness"])
        links.new(channel.outputs["Blue"], shader.inputs["Metallic"])
        if index in emission:
            links.new(bc.outputs["Color"], shader.inputs["Emission Color"])
            shader.inputs["Emission Strength"].default_value = emission[index]
        result.append(m)
    return result


def oval(builder, sections, material, sides=28):
    """Horizontal rings: z, centre x/y, half-width and half-depth."""
    rings = [[(x + w*math.cos(i*math.tau/sides), y + d*math.sin(i*math.tau/sides), z)
              for i in range(sides)] for z, x, y, w, d in sections]
    loft(builder, rings, material, smooth=True)


def limb(builder, sections, material, sides=20):
    """Swept garment cross sections, keeping the lateral axis continuous."""
    rings = []
    centers = [Vector(section[0]) for section in sections]
    for j, (center, width, depth) in enumerate(sections):
        tangent = (centers[min(j+1, len(centers)-1)]-centers[max(0, j-1)]).normalized()
        front = Vector((0, 1, 0))
        if abs(front.dot(tangent)) > .95:
            front = Vector((0, 0, 1))
        a = front.cross(tangent).normalized()
        b = tangent.cross(a)
        rings.append([tuple(Vector(center)+a*(width*math.cos(i*math.tau/sides))+
                            b*(depth*math.sin(i*math.tau/sides))) for i in range(sides)])
    loft(builder, rings, material, smooth=True)


def panel(builder, outline, thickness, material, bevel=.004):
    rear = [(x, y-thickness, z) for x,y,z in outline]
    loft(builder, [rear, outline], material, bevel=bevel, smooth=False)


def run(builder, points, radius, material):
    for a, b in zip(points, points[1:]):
        rod(builder, a, b, radius, material, 10)


def torso(mesh):
    oval(mesh, [
        (.91, 0, -.008, .147, .101), (.97, 0, -.008, .174, .112),
        (1.08, 0, -.015, .148, .103), (1.19, 0, -.020, .166, .108),
        (1.34, 0, -.024, .210, .132), (1.45, 0, -.023, .235, .122),
        (1.51, 0, -.020, .205, .100), (1.55, 0, -.019, .141, .082),
        (1.57, 0, -.015, .080, .062),
    ], CLOTH)
    oval(mesh, [(1.47,0,-.007,.080,.074),(1.57,0,-.011,.076,.071),
                (1.634,0,.003,.070,.064),(1.655,0,.015,.061,.062)], SKIN)
    oval(mesh, [(1.508,0,-.014,.130,.090),(1.548,0,-.010,.109,.092),
                (1.586,0,-.009,.087,.077)], GLOVE)
    # The pale, open flak cuirass follows the split-V from the cameo.
    for side in (-1, 1):
        def P(points):
            return [(side*x,y,z) for x,y,z in points]
        panel(mesh, P([(.019,.115,1.195),(.105,.103,1.183),(.173,.066,1.242),
                       (.199,.066,1.391),(.171,.058,1.481),(.109,.083,1.492),
                       (.091,.107,1.424),(.057,.119,1.358),(.020,.124,1.334)]),
              .037, ARMOR, .007)
        panel(mesh, P([(.139,.096,1.300),(.173,.074,1.299),(.184,.073,1.408),
                       (.157,.086,1.450),(.135,.098,1.444)]), .011, CAST, .003)
        panel(mesh, P([(.081,.123,1.379),(.118,.109,1.384),(.108,.114,1.406),
                       (.091,.120,1.400)]), .008, TRIM, .002)
        for z in (1.130,1.167):
            box(mesh, (side*.132,.029,z), (.080,.079,.026), CAST, .007,
                Matrix.Rotation(side*.35,3,"Z"))
        run(mesh, P([(.080,-.061,1.574),(.105,-.098,1.538),(.151,-.100,1.487),
                     (.171,-.126,1.392)]), .012, BOOT)
    oval(mesh, [(1.023,0,-.010,.165,.114),(1.039,0,-.010,.170,.118),
                (1.086,0,-.010,.166,.116)], GLOVE)
    box(mesh,(0,.113,1.056),(.083,.033,.056),CAST,.006)
    box(mesh,(0,.132,1.056),(.043,.009,.027),TRIM,.002)
    for side in (-1,1):
        box(mesh,(side*.149,.020,1.044),(.056,.092,.089),GLOVE,.011)
        box(mesh,(side*.153,.063,1.075),(.058,.019,.031),CAST,.004)
        box(mesh,(side*.099,-.100,1.084),(.061,.047,.080),BOOT,.007)


def apparatus(mesh):
    box(mesh,(0,-.148,1.372),(.304,.136,.275),GLOVE,.029)
    box(mesh,(0,-.218,1.381),(.245,.055,.218),ARMOR,.024)
    box(mesh,(0,-.252,1.389),(.128,.035,.173),CAST,.014)
    box(mesh,(0,-.272,1.428),(.062,.012,.054),TRIM,.006)
    for side in (-1,1):
        box(mesh,(side*.131,-.197,1.367),(.048,.074,.191),CAST,.011)
        for z in (1.313,1.331,1.349,1.367,1.385):
            box(mesh,(side*.088,-.248,z),(.026,.020,.006),BOOT,.002,segments=1)
        run(mesh, [(side*.118,-.198,1.482),(side*.108,-.178,1.543),
                   (side*.103,-.100,1.603),(side*.100,-.064,1.640)], .012, GLOVE)


def face(mesh):
    rings = [
        (1.625,.036,.023,.031), (1.654,.048,.022,.052),
        (1.680,.065,.017,.062), (1.715,.076,.007,.069),
        (1.754,.083,.002,.077), (1.790,.084,-.007,.080),
        (1.825,.081,-.011,.078), (1.855,.067,-.015,.064),
        (1.878,.044,-.025,.046), (1.888,.018,-.028,.021),
    ]
    oval(mesh, [(z,0,y,w,d) for z,w,y,d in rings], SKIN)
    # Brow bridge, nose profile, lips and strong jaw under the goggles.
    oval(mesh, [(1.695,0,.071,.014,.009),(1.706,0,.080,.019,.022),
                (1.725,0,.082,.013,.018),(1.759,0,.073,.009,.013)], SKIN, 20)
    run(mesh, [(-.020,.074,1.674),(-.010,.078,1.676),(0,.080,1.675),
               (.010,.078,1.676),(.020,.074,1.674)], .0025, GLOVE)
    for side in (-1,1):
        oval(mesh, [(1.695,side*.078,-.001,.009,.014),
                    (1.721,side*.084,.003,.014,.018),
                    (1.751,side*.082,.000,.011,.017)], SKIN, 18)
        run(mesh, [(side*.078,.030,1.770),(side*.088,.008,1.764),
                   (side*.092,-.042,1.758),(side*.080,-.068,1.749)], .015, GLOVE)
        box(mesh,(side*.088,-.027,1.753),(.029,.041,.051),CAST,.007)
        panel(mesh, [(side*.010,.091,1.742),(side*.057,.077,1.739),
                     (side*.073,.061,1.754),(side*.066,.069,1.778),
                     (side*.013,.094,1.780)], .022, CAST, .004)
        panel(mesh, [(side*.019,.097,1.749),(side*.052,.085,1.747),
                     (side*.061,.077,1.758),(side*.055,.084,1.769),
                     (side*.023,.097,1.772)], .009, OPTIC, .003)
    box(mesh,(0,.086,1.760),(.032,.022,.020),GLOVE,.004)
    run(mesh, [(-.080,-.058,1.75),(-.049,-.087,1.775),
               (0,-.093,1.785),(.049,-.087,1.775),(.080,-.058,1.75)], .011, BOOT)
    # A narrow cranial mount, not a closed helmet.
    run(mesh, [(.061,-.054,1.758),(.056,-.058,1.816),(.046,-.045,1.862),
               (.026,-.027,1.882)], .010, CAST)
    box(mesh,(.026,-.021,1.883),(.024,.033,.012),ARMOR,.004)


def glove(mesh, center, direction, raised):
    axis = Vector(direction).normalized()
    face_normal = Vector((0,1,0))
    transverse = axis.cross(face_normal).normalized()
    palm = Vector(center)
    limb(mesh, [(palm-axis*.038,.026,.021),(palm,.049,.024),
                (palm+axis*.035,.044,.023)], GLOVE, 16)
    for i, length in enumerate((.049,.056,.052,.041)):
        offset = (i-1.5)*.023
        begin = palm + transverse*offset + axis*.026
        bend = begin + axis*(length*.55)
        tip = begin + axis*length - face_normal*(.012 if raised else .023)
        limb(mesh, [(begin,.012,.011),(bend,.011,.010),(tip,.008,.008)], GLOVE, 12)
        box(mesh, bend+face_normal*.009, (.015,.009,.015), CAST, .002,segments=1)
    begin = palm - transverse*.040 - axis*.009
    end = begin - transverse*.020 + axis*.029 - face_normal*.007
    limb(mesh, [(begin,.015,.014),((begin+end)*.5,.013,.012),(end,.010,.009)], GLOVE, 12)


def arms(mesh):
    for side in (-1,1):
        raised = side == 1
        shoulder = Vector((side*.211,-.014,1.453))
        elbow = Vector((side*(.343 if raised else .304), .075 if raised else -.020, 1.409 if raised else 1.185))
        wrist = Vector((.205,.093,1.695) if raised else (-.326,.065,.984))
        upper = elbow-shoulder
        fore = wrist-elbow
        limb(mesh, [(shoulder,.074,.085),(shoulder+upper*.32,.082,.080),
                    (elbow-upper*.13,.063,.067),(elbow,.060,.061),
                    (elbow+fore*.22,.063,.052),(wrist-fore*.18,.042,.041),(wrist,.031,.032)], CLOTH)
        limb(mesh, [(shoulder+upper*t,r,d) for t,r,d in (
            (-.12,.053,.065),(.04,.088,.089),(.22,.094,.096),(.43,.072,.081),(.52,.054,.064)
        )], ARMOR)
        marker = shoulder+upper*.30+Vector((0,.085,0))
        box(mesh, marker, (.068,.021,.032), TRIM, .007)
        limb(mesh, [(elbow+fore*t,r,d) for t,r,d in (
            (.23,.060,.060),(.38,.064,.060),(.67,.051,.050),(.78,.042,.041)
        )], CAST)
        limb(mesh, [(elbow+fore*.75,.046,.044),(elbow+fore*.83,.042,.041)], ARMOR)
        limb(mesh, [(elbow+fore*.93,.043,.040),(wrist,.040,.038),(wrist+fore*.06,.034,.035)], GLOVE)
        if raised:
            panel(mesh, [(.285,.144,1.51),(.306,.144,1.52),(.267,.151,1.608),
                         (.248,.151,1.603)], .012, TRIM, .003)
            glove(mesh, (.170,.100,1.738), (-.86,.02,.50), True)
        else:
            glove(mesh, (-.330,.078,.949), (-.11,.13,-1), False)


def legs(mesh):
    for side in (-1,1):
        x = side*.145
        y = -.048 if side == 1 else .090
        hip = Vector((side*.100,-.002,1.025))
        knee = Vector((x,y+.023,.551))
        ankle = Vector((x+side*.015,y,.127))
        limb(mesh, [(hip,.097,.090),(hip.lerp(knee,.26),.106,.108),
                    (hip.lerp(knee,.74),.080,.081),(knee,.069,.072),
                    (knee.lerp(ankle,.28),.081,.084),(knee.lerp(ankle,.61),.066,.065),
                    (ankle,.050,.057)], CLOTH)
        panel(mesh, [(x-side*.069,y+.104,.624),(x+side*.051,y+.105,.631),
                     (x+side*.088,y+.106,.802),(x+side*.066,y+.114,.901),
                     (x-side*.046,y+.119,.913),(x-side*.082,y+.113,.807)],
              .033, ARMOR, .014)
        lim = knee.lerp(ankle,.10)
        box(mesh,(x,lim.y+.067,lim.z+.002),(.139,.069,.129),CAST,.018)
        box(mesh,(x,lim.y+.107,lim.z+.003),(.089,.021,.070),TRIM,.010)
        limb(mesh, [(knee.lerp(ankle,.44),.073,.071),
                    (knee.lerp(ankle,.59),.077,.077),(ankle,.064,.064)], BOOT)
        panel(mesh, [(x-.049,y+.066,.117),(x+.058,y+.067,.118),
                     (x+.065,y+.082,.306),(x+.042,y+.099,.358),
                     (x-.041,y+.099,.358),(x-.065,y+.082,.308)], .024, CAST, .011)
        fx = ankle.x
        oval(mesh, [(.0,fx,y+.055,.071,.122),(.021,fx,y+.055,.073,.124),
                    (.034,fx,y+.056,.073,.123)], BOOT)
        oval(mesh, [(.028,fx,y+.054,.070,.120),(.060,fx,y+.053,.069,.117),
                    (.090,fx,y+.025,.067,.097),(.109,fx,y+.007,.062,.080),
                    (.153,fx,y-.003,.057,.065)], GLOVE)
        box(mesh,(fx,y+.110,.066),(.122,.089,.057),CAST,.012)
        for dx in (-.056,.056):
            for yy in (-.030,.0,.032,.064,.096,.128):
                box(mesh,(fx+dx,y+yy,.019),(.024,.018,.027),BOOT,.003,segments=1)


def generate(output, save_blend):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    bpy.context.scene.unit_settings.system = "METRIC"
    mats = materials()
    root = empty("InitiateRig")
    root["reference"] = REFERENCE
    root["pose"] = "Psychic focus, right hand at temple"
    root["forward"] = "+Y in Blender; -Z in glTF"
    root["seed"] = SEED
    objects = [root]
    for tag, fill in (
        ("Initiate_FlakVest", torso), ("Initiate_PsionicPack", apparatus),
        ("Initiate_HeadAndOptics", face), ("Initiate_ArmsAndGloves", arms),
        ("Initiate_LegsAndBoots", legs),
    ):
        builder = MeshBuilder(tag)
        fill(builder)
        assert all(math.isfinite(x) for vertex in builder.vertices for x in vertex)
        obj = builder.finish(mats, root, Vector((0,0,0)))
        objects.append(obj)
    points = np.asarray([tuple(v.co) for o in objects[1:] for v in o.data.vertices])
    low, high = points.min(0), points.max(0)
    assert abs(low[2]) < 1e-5 and 1.86 < high[2] < 1.92
    assert max(abs(low[0]), abs(high[0])) < .48 and max(abs(low[1]), abs(high[1])) < .39
    root["dimensions_m"] = list(map(float, high-low))
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = root
    assert bpy.ops.export_scene.gltf(
        filepath=str(output), export_format="GLB", use_selection=True,
        export_texcoords=True, export_normals=True, export_materials="EXPORT",
        export_animations=False, export_extras=True, export_yup=True,
        export_cameras=False, export_lights=False,
    ) == {"FINISHED"}
    data = output.read_bytes()
    magic, version, total, js_size, js_tag = struct.unpack_from("<4s4I", data)
    assert (magic, version, total, js_tag) == (b"glTF", 2, len(data), 0x4E4F534A)
    gltf = json.loads(data[20:20+js_size])
    assert len(gltf["meshes"]) == 5 and len(gltf["materials"]) == 8
    assert not gltf.get("cameras") and "KHR_lights_punctual" not in gltf.get("extensionsUsed", [])
    assert all("bufferView" in img and "uri" not in img for img in gltf["images"])
    assert all("uri" not in buf for buf in gltf["buffers"])
    for mat in gltf["materials"]:
        pbr = mat["pbrMetallicRoughness"]
        a, b = (gltf["textures"][pbr[key]["index"]]["source"]
                for key in ("baseColorTexture", "metallicRoughnessTexture"))
        assert a != b, mat["name"]
    assert sum("emissiveTexture" in m for m in gltf["materials"]) == 1
    triangles = sum(gltf["accessors"][p["indices"]]["count"]//3
                    for m in gltf["meshes"] for p in m["primitives"])
    assert 5000 < triangles < 26000 and len(data) < 6_000_000
    print(f"Initiate: {high-low} m, {triangles} triangles, {len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}")
    if save_blend:
        bpy.ops.wm.save_as_mainfile(filepath=str(output_path("target/initiate-stage/initiate.blend", ".blend")))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", default="assets/rts/initiate.glb")
    parser.add_argument("--save-blend", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    generate(output_path(args.output, ".glb"), args.save_blend)
