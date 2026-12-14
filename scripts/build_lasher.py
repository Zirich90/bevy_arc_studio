import argparse
import json
import math
from pathlib import Path
import struct
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector
import numpy as np


ROOT = Path(__file__).resolve().parents[1]
SEED = 17011999
OLIVE, BRONZE, TRACK, RUBBER, STEEL, TEAM, LAMP, RED = range(8)
TURRET_PIVOT = Vector((0.0, 0.035, 1.065))
BARREL_PIVOT = Vector((0.0, 0.64, 1.255))
SURFACES = (
    ("Olive painted armor", (0.285, 0.285, 0.168), 0.48, 0.38),
    ("Bronze armor and road wheels", (0.375, 0.320, 0.194), 0.43, 0.58),
    ("Blackened track steel", (0.083, 0.090, 0.080), 0.66, 0.72),
    ("Carbon rubber", (0.033, 0.039, 0.034), 0.83, 0.0),
    ("Worn mechanical steel", (0.258, 0.276, 0.245), 0.36, 0.82),
    ("Purple team paint", (0.335, 0.115, 0.425), 0.44, 0.22),
    ("Warm protected headlamps", (0.83, 0.77, 0.53), 0.22, 0.05),
    ("Rear red lenses", (0.43, 0.040, 0.024), 0.25, 0.04),
)


def output_path(value, suffix):
    path = Path(value).expanduser()
    path = (ROOT / path).resolve() if not path.is_absolute() else path.resolve()
    if path.suffix.lower() != suffix:
        raise ValueError(f"Expected {suffix}: {path}")
    ancestor = path.parent
    while not ancestor.exists():
        ancestor = ancestor.parent
    if not ancestor.is_dir():
        raise NotADirectoryError(ancestor)
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists() and not path.is_file():
        raise ValueError(f"Not a file: {path}")
    return path


def low_noise(rng, size, cells):
    grid = rng.uniform(-1.0, 1.0, (cells + 1, cells + 1))
    coords = np.linspace(0, cells, size, endpoint=False)
    indices = coords.astype(np.int32)
    fraction = coords - indices
    fraction = fraction * fraction * (3.0 - 2.0 * fraction)
    a = grid[indices[:, None], indices[None, :]]
    b = grid[indices[:, None], indices[None, :] + 1]
    c = grid[indices[:, None] + 1, indices[None, :]]
    d = grid[indices[:, None] + 1, indices[None, :] + 1]
    top = a * (1 - fraction[None, :]) + b * fraction[None, :]
    bottom = c * (1 - fraction[None, :]) + d * fraction[None, :]
    return top * (1 - fraction[:, None]) + bottom * fraction[:, None]


def paint_line(mask, start, end, strength, width=1):
    x0, y0 = start
    x1, y1 = end
    steps = max(abs(x1 - x0), abs(y1 - y0), 2)
    t = np.linspace(0, 1, steps * 2)
    x = np.rint(x0 + (x1 - x0) * t).astype(np.int32)
    y = np.rint(y0 + (y1 - y0) * t).astype(np.int32)
    fade = strength * np.sin(t * math.pi) ** 0.35
    for shift in range(width):
        xx = np.clip(x + shift, 0, mask.shape[1] - 1)
        yy = np.clip(y, 0, mask.shape[0] - 1)
        np.maximum.at(mask, (yy, xx), fade)


def packed_image(name, pixels, color_space):
    height, width = pixels.shape[:2]
    image = bpy.data.images.new(name, width=width, height=height, alpha=False)
    image.colorspace_settings.name = color_space
    image.pixels.foreach_set(np.ascontiguousarray(pixels, dtype=np.float32).ravel())
    image.update()
    image.file_format = "PNG"
    image.pack()
    assert image.packed_file is not None
    return image


def make_materials():
    size = 512
    color = np.ones((size * 2, size * 4, 4), dtype=np.float32)
    orm = np.ones_like(color)
    rng = np.random.default_rng(SEED)
    for tile, (_, tint, roughness, metallic) in enumerate(SURFACES):
        broad = low_noise(rng, size, 7)
        grain = rng.normal(0.0, 0.003, (size, size))
        brushed = low_noise(rng, size, 45) * 0.008
        scratches = np.zeros((size, size), dtype=np.float32)
        # Sparse dragged scratches, not isotropic random chips or polka dots.
        if tile not in (RUBBER, LAMP, RED):
            for _ in range(58):
                x, y = rng.integers(12, size - 12, 2)
                length = int(rng.integers(10, 84))
                paint_line(scratches, (x, y), (x + int(length * 0.28), y + length),
                           float(rng.uniform(0.12, 0.55)))
        variation = broad * 0.055 + brushed + grain
        if tile in (LAMP, RED):
            variation *= 0.15
        rgb = np.array(tint)[None, None, :] * (1.0 + variation[..., None])
        rgb += scratches[..., None] * np.array((0.095, 0.084, 0.061))
        row, col = divmod(tile, 4)
        ys, xs = slice(row * size, (row + 1) * size), slice(col * size, (col + 1) * size)
        color[ys, xs, :3] = np.round(np.clip(rgb, 0.0, 1.0) * 255) / 255
        orm[ys, xs, 1] = np.round(np.clip(
            roughness + broad * 0.045 + grain * 2 - scratches * 0.16, 0.12, 0.95
        ) * 255) / 255
        orm[ys, xs, 2] = np.round(np.clip(metallic + scratches * 0.12, 0, 1) * 255) / 255
    base_image = packed_image("Lasher_PaintedSteel_BaseColor", color, "sRGB")
    orm_image = packed_image("Lasher_PaintedSteel_ORM", orm, "Non-Color")
    materials = []
    for index, (name, tint, roughness, metallic) in enumerate(SURFACES):
        material = bpy.data.materials.new(name)
        material.diffuse_color = (*tint, 1.0)
        material.use_nodes = True
        material.roughness, material.metallic = roughness, metallic
        nodes, links = material.node_tree.nodes, material.node_tree.links
        shader = nodes.get("Principled BSDF")
        base = nodes.new("ShaderNodeTexImage")
        base.image = base_image
        packed = nodes.new("ShaderNodeTexImage")
        packed.image = orm_image
        separate = nodes.new("ShaderNodeSeparateColor")
        links.new(base.outputs["Color"], shader.inputs["Base Color"])
        links.new(packed.outputs["Color"], separate.inputs["Color"])
        links.new(separate.outputs["Green"], shader.inputs["Roughness"])
        links.new(separate.outputs["Blue"], shader.inputs["Metallic"])
        if index in (LAMP, RED):
            links.new(base.outputs["Color"], shader.inputs["Emission Color"])
            shader.inputs["Emission Strength"].default_value = 0.65 if index == LAMP else 0.35
        materials.append(material)
    return materials


class MeshBuilder:
    def __init__(self, name):
        self.name = name
        self.vertices = []
        self.faces = []
        self.face_materials = []
        self.smooth = []
        self.uvs = []
        self.parts = 0

    def add(self, vertices, faces, material, bevel=0.0, segments=2, smooth=False,
            wear=False):
        bm = bmesh.new()
        try:
            verts = [bm.verts.new(v) for v in vertices]
            for indices in faces:
                face = bm.faces.new([verts[i] for i in indices])
                face.material_index = material
                face.smooth = smooth and len(indices) <= 4
            bm.normal_update()
            bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
            if bevel:
                edges = [e for e in bm.edges if e.is_manifold and e.calc_face_angle() > 0.52]
                if edges:
                    result = bmesh.ops.bevel(
                        bm, geom=edges, offset=bevel, segments=segments,
                        affect="EDGES", profile=0.5, clamp_overlap=True,
                        material=BRONZE if wear else material,
                    )
                    for face in result["faces"]:
                        face.smooth = True
            bm.normal_update()
            bm.verts.index_update()
            points = [v.co.copy() for v in bm.verts]
            low = [min(v[i] for v in points) for i in range(3)]
            span = [max(v[i] for v in points) - low[i] for i in range(3)]
            offset = len(self.vertices)
            self.vertices.extend(tuple(v) for v in points)
            # Independent, padded atlas windows keep mipmaps away from adjacent paints.
            phase = (self.parts * 0.61803398875) % 1.0
            margin = 0.07 + phase * 0.12
            coverage = 0.74
            for face in bm.faces:
                indices = [v.index for v in face.verts]
                self.faces.append(tuple(offset + i for i in indices))
                self.face_materials.append(face.material_index)
                self.smooth.append(face.smooth)
                axis = max(range(3), key=lambda i: abs(face.normal[i]))
                u, v = [(1, 2), (0, 2), (0, 1)][axis]
                row, col = divmod(face.material_index, 4)
                self.uvs.append([
                    ((col + margin + coverage * (points[i][u] - low[u]) / max(span[u], 1e-6)) / 4,
                     (row + margin + coverage * (points[i][v] - low[v]) / max(span[v], 1e-6)) / 2)
                    for i in indices
                ])
            self.parts += 1
        finally:
            bm.free()

    def finish(self, materials, parent, pivot):
        mesh = bpy.data.meshes.new(self.name)
        mesh.from_pydata([Vector(v) - pivot for v in self.vertices], [], self.faces)
        mesh.update()
        for material in materials:
            mesh.materials.append(material)
        uv = mesh.uv_layers.new(name="PaintAtlasUV")
        for polygon, material, smooth, coords in zip(
                mesh.polygons, self.face_materials, self.smooth, self.uvs):
            polygon.material_index = material
            polygon.use_smooth = smooth
            for loop_index, coord in zip(polygon.loop_indices, coords):
                uv.data[loop_index].uv = coord
        obj = bpy.data.objects.new(self.name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        obj.parent = parent
        return obj


def loft(builder, rings, material, bevel=0, smooth=False, wear=False):
    count = len(rings[0])
    assert count >= 3 and all(len(ring) == count for ring in rings)
    vertices = [v for ring in rings for v in ring]
    faces = [tuple(reversed(range(count)))]
    for row in range(len(rings) - 1):
        for i in range(count):
            j = (i + 1) % count
            faces.append((row * count + i, row * count + j,
                          (row + 1) * count + j, (row + 1) * count + i))
    faces.append(tuple((len(rings) - 1) * count + i for i in range(count)))
    builder.add(vertices, faces, material, bevel, smooth=smooth, wear=wear)


def box(builder, center, dimensions, material, bevel=0.006, rotation=None, segments=2):
    c = Vector(center)
    dx, dy, dz = (s / 2 for s in dimensions)
    points = [Vector((x, y, z)) for z in (-dz, dz) for y in (-dy, dy) for x in (-dx, dx)]
    points = [c + (rotation @ p if rotation is not None else p) for p in points]
    faces = [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4),
             (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]
    builder.add(points, faces, material, bevel, segments=segments)


def prism(builder, outline, bottom, top, material, bevel=0.009, wear=False):
    loft(builder, [[(x, y, z) for x, y in outline] for z in (bottom, top)],
         material, bevel, wear=wear)


def basis(axis):
    axis = Vector(axis).normalized()
    helper = Vector((0, 0, 1)) if abs(axis.z) < 0.9 else Vector((1, 0, 0))
    u = helper.cross(axis).normalized()
    return axis, u, axis.cross(u).normalized()


def lathe(builder, center, axis, profile, material, sides=32, closed=False, bevel=0,
          radial_scale=1.0):
    axis, u, v = basis(axis)
    center = Vector(center)
    rings = [[center + axis * distance + radius * radial_scale * (
        math.cos(2 * math.pi * i / sides) * u + math.sin(2 * math.pi * i / sides) * v
    ) for i in range(sides)] for distance, radius in profile]
    if not closed:
        loft(builder, rings, material, bevel, smooth=True)
        return
    vertices = [p for ring in rings for p in ring]
    faces = []
    for row in range(len(rings)):
        next_row = (row + 1) % len(rings)
        for i in range(sides):
            j = (i + 1) % sides
            faces.append((row * sides + i, row * sides + j,
                          next_row * sides + j, next_row * sides + i))
    builder.add(vertices, faces, material, smooth=True)


def rod(builder, start, end, radius, material, sides=12):
    start, end = Vector(start), Vector(end)
    lathe(builder, start, end - start, [(0, radius), ((end - start).length, radius)],
          material, sides)


def torus(builder, center, axis, major, minor, material, sides=28, tube_sides=8):
    axis, u, v = basis(axis)
    center = Vector(center)
    vertices, faces = [], []
    for i in range(sides):
        direction = math.cos(i * math.tau / sides) * u + math.sin(i * math.tau / sides) * v
        for j in range(tube_sides):
            angle = j * math.tau / tube_sides
            vertices.append(center + direction * (major + minor * math.cos(angle))
                            + axis * minor * math.sin(angle))
    for i in range(sides):
        for j in range(tube_sides):
            faces.append((i * tube_sides + j, ((i + 1) % sides) * tube_sides + j,
                          ((i + 1) % sides) * tube_sides + (j + 1) % tube_sides,
                          i * tube_sides + (j + 1) % tube_sides))
    builder.add(vertices, faces, material, smooth=True)


def bolt(builder, center, axis=(0, 0, 1), radius=0.016, material=STEEL):
    lathe(builder, center, axis, [(0, radius * 1.2), (0.008, radius * 1.2),
                                 (0.008, radius), (0.022, radius)], material, sides=6)


def handle(builder, start, end, normal=(0, 0, 1), height=0.038):
    start, end, normal = Vector(start), Vector(end), Vector(normal)
    a, b = start + normal * height, end + normal * height
    rod(builder, start, a, 0.011, STEEL)
    rod(builder, a, b, 0.011, STEEL)
    rod(builder, b, end, 0.011, STEEL)


def hull_geometry(hull):
    sections = (
        (-1.65, 0.75, 0.41, 0.67, 0.83, 0.73),
        (-1.34, 0.91, 0.30, 0.72, 0.96, 0.80),
        (-0.70, 0.96, 0.29, 0.73, 0.98, 0.85),
        (0.66, 0.96, 0.29, 0.73, 0.98, 0.84),
        (1.08, 0.90, 0.34, 0.70, 0.87, 0.79),
        (1.69, 0.73, 0.47, 0.58, 0.67, 0.72),
    )
    rings = []
    for y, width, bottom, shoulder, top, roof in sections:
        rings.append([(-width * 0.77, y, bottom), (width * 0.77, y, bottom),
                      (width, y, shoulder), (roof, y, top),
                      (-roof, y, top), (-width, y, shoulder)])
    loft(hull, rings, OLIVE, bevel=0.018, wear=True)
    # Segmented sloping glacis follows the actual low nose, not a stacked box.
    for side in (-1, 1):
        x0, x1 = side * 0.045, side * 0.68
        loft(hull, [
            [(x0, 0.82, 0.951), (x1, 0.82, 0.951),
             (x1, 1.60, 0.706), (x0, 1.60, 0.706)],
            [(x0, 0.82, 0.974), (x1, 0.82, 0.974),
             (x1, 1.60, 0.729), (x0, 1.60, 0.729)],
        ], BRONZE, bevel=0.012)
        for y in (-1.13, -0.53, 0.07, 0.67):
            x = side * 1.015
            outline = [(x - 0.175, y - 0.28), (x + 0.175, y - 0.28),
                       (x + 0.175, y + 0.22), (x + 0.11, y + 0.28),
                       (x - 0.11, y + 0.28), (x - 0.175, y + 0.22)]
            prism(hull, outline, 0.803, 0.875, OLIVE, bevel=0.013, wear=True)
            for yy in (y - 0.19, y + 0.16):
                bolt(hull, (side * 1.13, yy, 0.877), radius=0.012, material=BRONZE)
            box(hull, (side * 1.186, y, 0.77), (0.035, 0.46, 0.115),
                BRONZE, 0.008)
        # Chamfered front and rear mudguards leave wheel faces visible.
        for front in (-1, 1):
            y = front * 1.36
            loft(hull, [
                [(side * 0.82, y - front * 0.15, 0.80), (side * 1.18, y - front * 0.15, 0.80),
                 (side * 1.14, y + front * 0.16, 0.69), (side * 0.84, y + front * 0.16, 0.69)],
                [(side * 0.82, y - front * 0.15, 0.84), (side * 1.18, y - front * 0.15, 0.84),
                 (side * 1.14, y + front * 0.16, 0.73), (side * 0.84, y + front * 0.16, 0.73)],
            ], OLIVE, bevel=0.008)
        box(hull, (side * 0.36, -1.09, 0.958), (0.57, 0.53, 0.032), TRACK)
        for j in range(11):
            box(hull, (side * 0.36, -1.32 + j * 0.046, 0.984),
                (0.50, 0.024, 0.030), OLIVE, 0.003,
                Matrix.Rotation(math.radians(-18), 3, "X"), segments=1)
        for yy in (-1.37, -0.81):
            for xx in (side * 0.10, side * 0.64):
                bolt(hull, (xx, yy, 0.972), radius=0.012)
        box(hull, (side * 0.60, 1.32, 0.833), (0.19, 0.13, 0.115), TRACK, 0.018)
        lathe(hull, (side * 0.60, 1.395, 0.836), (0, 1, 0),
              [(0, 0.060), (0.024, 0.059), (0.030, 0.049)], BRONZE, 24)
        lathe(hull, (side * 0.60, 1.426, 0.836), (0, 1, 0),
              [(0, 0.045), (0.008, 0.042)], LAMP, 24)
        for xx in (-0.050, 0.050):
            rod(hull, (side * 0.60 + xx, 1.441, 0.79),
                (side * 0.60 + xx, 1.441, 0.88), 0.006, TRACK, 8)
        box(hull, (side * 0.67, -1.627, 0.734), (0.15, 0.045, 0.077), TRACK)
        box(hull, (side * 0.67, -1.655, 0.734), (0.095, 0.018, 0.040), RED, 0.006)
        for yy in (-1.665, 1.652):
            box(hull, (side * 0.48, yy, 0.55), (0.12, 0.075, 0.095), BRONZE)
            torus(hull, (side * 0.48, yy, 0.50), (0, 1, 0), 0.051, 0.014, STEEL, 20)
        lathe(hull, (side * 0.42, -1.60, 0.67), (0, -1, 0),
              [(0, 0.086), (0.095, 0.086), (0.12, 0.065),
               (0.12, 0.047), (0.035, 0.047)], TRACK, 24, closed=True)
        rod(hull, (side * 0.42, -1.61, 0.66),
            (side * 0.42, -1.64, 0.66), 0.044, RUBBER, 20)
        handle(hull, (side * 0.58, -0.65, 0.986), (side * 0.58, -0.41, 0.986))
    prism(hull, [(-0.22, 0.63), (0.22, 0.63), (0.26, 0.72),
                 (0.22, 0.94), (-0.22, 0.94), (-0.26, 0.72)],
          0.971, 1.009, OLIVE, 0.012, wear=True)
    box(hull, (0, 0.87, 1.035), (0.22, 0.085, 0.055), BRONZE)
    box(hull, (0, 0.916, 1.039), (0.16, 0.013, 0.025), TRACK, 0.002)
    handle(hull, (-0.08, 0.69, 1.012), (0.08, 0.69, 1.012))
    # A stowed tool and its two retaining straps belong to the mechanical deck.
    rod(hull, (-0.73, -1.28, 1.014), (-0.73, -0.60, 1.014), 0.018, BRONZE)
    box(hull, (-0.73, -1.33, 1.014), (0.115, 0.15, 0.020), STEEL, 0.015)
    for y in (-1.15, -0.76):
        box(hull, (-0.73, y, 1.031), (0.08, 0.028, 0.03), TRACK, 0.003)


def track_point(distance):
    radius, half, height = 0.365, 1.16, 0.425
    straight, arc = half * 2, math.pi * radius
    length = 2 * straight + 2 * arc
    s = distance % length
    if s < straight:
        return Vector((0, -half + s, height - radius)), 0.0
    s -= straight
    if s < arc:
        angle = -math.pi / 2 + s / radius
        return Vector((0, half + radius * math.cos(angle), height + radius * math.sin(angle))), angle + math.pi / 2
    s -= arc
    if s < straight:
        return Vector((0, half - s, height + radius)), math.pi
    angle = math.pi / 2 + (s - straight) / radius
    return Vector((0, -half + radius * math.cos(angle), height + radius * math.sin(angle))), angle + math.pi / 2


def running_gear(track, side):
    center_x = side * 0.97
    length = 4 * 1.16 + math.tau * 0.365
    count = 72
    pitch = length / count
    for i in range(count):
        center, angle = track_point(i * pitch + pitch * 0.5)
        center.x = center_x
        rotation = Matrix.Rotation(angle, 3, "X")
        box(track, center, (0.435, pitch * 0.89, 0.060), TRACK,
            0.007, rotation, segments=1)
        for x in (-0.108, 0.108):
            local = Vector((x, 0.0, -0.040))
            box(track, center + rotation @ local, (0.191, pitch * 0.24, 0.027),
                STEEL, 0.003, rotation, segments=1)
        # Hollow space between shoes stays real geometry; no solid black belt.
        local_points = [(-0.030, -0.025, 0.028), (0.030, -0.025, 0.028),
                        (0.030, 0.025, 0.028), (-0.030, 0.025, 0.028),
                        (-0.012, -0.018, 0.096), (0.012, -0.018, 0.096),
                        (0.012, 0.018, 0.096), (-0.012, 0.018, 0.096)]
        track.add([center + rotation @ Vector(p) for p in local_points],
                  [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4),
                   (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], TRACK)
        pin = center + rotation @ Vector((side * 0.218, -pitch * 0.32, 0))
        lathe(track, pin, (side, 0, 0), [(0, 0.017), (0.018, 0.017)], BRONZE, 12)
    road_scale, road_z = 0.77, 0.295
    road_positions = (-0.82, -0.41, 0, 0.41, 0.82)
    assert 0.265 * road_scale * 2 < 0.41
    assert math.hypot(1.24 - 0.82, 0.475 - road_z) > 0.265 * road_scale + 0.288 * 0.8
    for y in road_positions:
        center = (center_x, y, road_z)
        rod(track, (side * 0.70, y + 0.10, 0.59),
            (side * 0.98, y, road_z), 0.049, TRACK, 16)
        for a, b in ((-0.14, -0.045), (0.045, 0.137)):
            lathe(track, center, (side, 0, 0),
                  [(a, 0.235), (a + 0.014, 0.265), (b - 0.014, 0.265), (b, 0.238)],
                  RUBBER, 32, radial_scale=road_scale)
        lathe(track, center, (side, 0, 0), [(-0.145, 0.212), (-0.158, 0.196)],
              BRONZE, 24, radial_scale=road_scale)
        lathe(track, center, (side, 0, 0),
              [(0.138, 0.222), (0.156, 0.222), (0.166, 0.199),
               (0.144, 0.164), (0.160, 0.120), (0.176, 0.082)],
              BRONZE, 32, radial_scale=road_scale)
        lathe(track, center, (side, 0, 0),
              [(0.176, 0.083), (0.197, 0.074), (0.204, 0.048)],
              TRACK, 24, radial_scale=road_scale)
        lathe(track, center, (side, 0, 0), [(0.204, 0.046), (0.212, 0.040)],
              BRONZE, 20, radial_scale=road_scale)
        for i in range(6):
            angle = math.tau * i / 6
            bolt(track, (center_x + side * 0.150, y + 0.144 * road_scale * math.cos(angle),
                         road_z + 0.144 * road_scale * math.sin(angle)),
                 (side, 0, 0), radius=0.010)
    for end in (-1, 1):
        y, z = end * 1.24, 0.475
        center = Vector((center_x, y, z))
        for a, b in ((-0.14, -0.045), (0.045, 0.144)):
            lathe(track, center, (side, 0, 0),
                  [(a, 0.259), (a + 0.015, 0.288), (b - 0.015, 0.288), (b, 0.250)],
                  TRACK, 40, radial_scale=0.8)
        lathe(track, center, (side, 0, 0),
              [(0.145, 0.246), (0.164, 0.240), (0.166, 0.209),
               (0.147, 0.184), (0.155, 0.096), (0.194, 0.069)],
              BRONZE, 32, radial_scale=0.8)
        for i in range(10):
            angle = math.tau * i / 10
            hole = (center_x + side * 0.164, y + 0.130 * math.cos(angle),
                    z + 0.130 * math.sin(angle))
            lathe(track, hole, (side, 0, 0), [(0, 0.023), (0.002, 0.020)], TRACK, 12)
        if end == -1:
            for i in range(16):
                angle = math.tau * i / 16
                position = center + Vector((0, math.cos(angle) * 0.234, math.sin(angle) * 0.234))
                for offset_x in (-0.094, 0.094):
                    box(track, position + Vector((offset_x, 0, 0)),
                        (0.110, 0.046, 0.044), STEEL, 0.004,
                        Matrix.Rotation(angle, 3, "X"), segments=1)
        bolt(track, (center_x + side * 0.197, y, z), (side, 0, 0), radius=0.034)
    for y in (-0.69, 0.0, 0.69):
        for a, b in ((-0.10, -0.04), (0.04, 0.13)):
            lathe(track, (center_x, y, 0.681), (side, 0, 0),
                  [(a, 0.054), (a + 0.012, 0.083), (b - 0.012, 0.083), (b, 0.054)], TRACK, 24)
        bolt(track, (center_x + side * 0.132, y, 0.681), (side, 0, 0), radius=0.024)


TURRET_RINGS = (
    (1.075, 0.45, 0.50), (1.104, 0.565, 0.595),
    (1.160, 0.623, 0.645), (1.240, 0.622, 0.630),
    (1.310, 0.575, 0.565), (1.375, 0.480, 0.478),
    (1.417, 0.358, 0.375), (1.437, 0.240, 0.270),
)


def turret_point(ring, angle, offset=0):
    z, width, length = ring
    x = width * math.cos(angle)
    y = length * math.sin(angle)
    # Restrained cast cheeks and clipped front, not a sphere or Abrams bustle.
    if y > length * 0.83:
        y = length * 0.83 + (y - length * 0.83) * 0.36
    return Vector((x * (1 + offset), y * (1 + offset) + TURRET_PIVOT.y, z + offset))


def turret_geometry(turret, barrel):
    lathe(turret, (0, TURRET_PIVOT.y, 1.001), (0, 0, 1),
          [(0, 0.458), (0.028, 0.495), (0.060, 0.495), (0.079, 0.445)], TRACK, 48)
    rings = [[turret_point(ring, i * math.tau / 48) for i in range(48)]
             for ring in TURRET_RINGS]
    loft(turret, rings, OLIVE, smooth=True)
    for start in (-46, 162):
        vertices, faces = [], []
        for ring in TURRET_RINGS[3:7]:
            vertices.extend(turret_point(ring, math.radians(start + 64 * i / 12), 0.0025)
                            for i in range(13))
        for row in range(3):
            for i in range(12):
                a = row * 13 + i
                faces.append((a, a + 1, a + 14, a + 13))
        turret.add(vertices, faces, TEAM, smooth=True)
    lathe(turret, (-0.125, -0.045, 1.424), (0, 0, 1),
          [(0, 0.181), (0.024, 0.187), (0.044, 0.173)], BRONZE, 32)
    lathe(turret, (-0.125, -0.045, 1.466), (0, 0, 1),
          [(0, 0.157), (0.016, 0.157), (0.025, 0.144)], TEAM, 32)
    handle(turret, (-0.20, -0.075, 1.493), (-0.075, -0.075, 1.493), height=0.025)
    box(turret, (-0.125, -0.227, 1.449), (0.13, 0.065, 0.045), STEEL)
    for i in range(4):
        angle = math.radians(20 + i * 70)
        x, y = -0.125 + 0.16 * math.cos(angle), -0.045 + 0.16 * math.sin(angle)
        bolt(turret, (x, y, 1.474), radius=0.008, material=BRONZE)
    for x, y, z in ((0.23, 0.15, 1.427), (-0.23, 0.32, 1.400)):
        box(turret, (x, y, z), (0.17, 0.105, 0.078), BRONZE, 0.012)
        box(turret, (x, y + 0.057, z + 0.004), (0.119, 0.019, 0.034), TRACK, 0.002)
    for side in (-1, 1):
        angles = (-32, -8) if side == 1 else (212, 188)
        handle(turret, turret_point(TURRET_RINGS[4], math.radians(angles[0])),
               turret_point(TURRET_RINGS[4], math.radians(angles[1])), height=0.035)
        torus(turret, (side * 0.48, 0.29, 1.333), (0, 1, 0), 0.031, 0.009, STEEL, 20)
        for degrees in (-30, 0, 30):
            angle = math.radians(degrees + (180 if side == -1 else 0))
            point = turret_point((1.188, 0.62265, 0.63975), angle)
            bolt(turret, point, (math.cos(angle), math.sin(angle), 0),
                 radius=0.012, material=BRONZE)
    lathe(turret, (0.38, -0.32, 1.355), (0, 0, 1),
          [(0, 0.055), (0.035, 0.048), (0.071, 0.021)], TRACK, 20)
    for i in range(4):
        torus(turret, (0.38, -0.32, 1.397 + i * 0.009), (0, 0, 1),
              0.021, 0.004, BRONZE, 16, 6)
    rod(turret, (0.38, -0.32, 1.425), (0.39, -0.345, 1.704), 0.006, STEEL, 10)
    lathe(barrel, (0, 0.46, 1.255), (0, 1, 0),
          [(0, 0.176), (0.09, 0.184), (0.17, 0.158), (0.25, 0.102)], BRONZE, 32)
    for side in (-1, 1):
        lathe(barrel, (side * 0.177, 0.565, 1.255), (side, 0, 0),
              [(0, 0.093), (0.037, 0.081), (0.044, 0.057)], OLIVE, 24)
        bolt(barrel, (side * 0.224, 0.565, 1.255), (side, 0, 0), radius=0.028)
    lathe(barrel, (0, 0.69, 1.255), (0, 1, 0),
          [(0, 0.092), (0.10, 0.094), (0.13, 0.080), (0.43, 0.073),
           (0.48, 0.066), (0.54, 0.062), (1.83, 0.047)], OLIVE, 32)
    for y, radius in ((0.82, 0.087), (1.16, 0.078), (1.25, 0.071), (2.48, 0.054)):
        lathe(barrel, (0, y, 1.255), (0, 1, 0),
              [(0, radius), (0.025, radius), (0.032, radius - 0.007)], BRONZE, 24)
    lathe(barrel, (0, 2.525, 1.255), (0, 1, 0),
          [(0, 0.051), (0.025, 0.063), (0.145, 0.060),
           (0.16, 0.053), (0.16, 0.035), (0.018, 0.035)], STEEL, 32, closed=True)
    lathe(barrel, (0, 2.54, 1.255), (0, 1, 0), [(0, 0.034), (0.002, 0.034)], RUBBER, 24)


def empty(name, parent=None, location=(0, 0, 0)):
    obj = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(obj)
    obj.parent = parent
    obj.location = location
    return obj


def build_tank(materials):
    hull = MeshBuilder("Lasher_Hull")
    left, right = MeshBuilder("Lasher_Track_Left"), MeshBuilder("Lasher_Track_Right")
    turret, barrel = MeshBuilder("Lasher_TurretArmor"), MeshBuilder("Lasher_BarrelMesh")
    hull_geometry(hull)
    running_gear(left, -1)
    running_gear(right, 1)
    turret_geometry(turret, barrel)
    builders = (hull, left, right, turret, barrel)
    points = np.asarray([v for builder in builders for v in builder.vertices])
    assert np.isfinite(points).all(), "Non-finite geometry"
    ground = Vector((0, 0, float(points[:, 2].min())))
    root = empty("LasherTank")
    root["forward"] = "+Y in Blender; -Z in glTF"
    root["reference"] = "Mental Omega official Lasher eight-angle silhouette"
    root["seed"] = SEED
    turret_node = empty("Lasher_Turret", root, TURRET_PIVOT - ground)
    barrel_node = empty("Lasher_Barrel", turret_node, BARREL_PIVOT - TURRET_PIVOT)
    meshes = [builder.finish(materials, root, ground) for builder in (hull, left, right)]
    meshes.append(turret.finish(materials, turret_node, TURRET_PIVOT))
    meshes.append(barrel.finish(materials, barrel_node, BARREL_PIVOT))
    bpy.context.view_layer.update()
    world_points = np.asarray([tuple(obj.matrix_world @ v.co) for obj in meshes for v in obj.data.vertices])
    bounds = world_points.max(axis=0) - world_points.min(axis=0)
    assert np.isfinite(world_points).all() and abs(world_points[:, 2].min()) < 1e-5
    assert 2.30 < bounds[0] < 2.55 and 4.20 < bounds[1] < 4.60 and 1.60 < bounds[2] < 1.82, bounds
    triangles = 0
    for obj in meshes:
        obj.data.calc_loop_triangles()
        triangles += len(obj.data.loop_triangles)
        assert len(obj.data.uv_layers) == 1 and len(obj.data.vertices) > 100
    assert 30000 <= triangles <= 80000, f"Triangle budget: {triangles}"
    primitives = sum(len(set(p.material_index for p in obj.data.polygons)) for obj in meshes)
    assert sum(b.parts for b in builders) > 600 and primitives <= 30
    root["dimensions_m"] = list(map(float, bounds))
    root["triangles"] = triangles
    root["material_primitives"] = primitives
    print(f"Lasher: {bounds[0]:.3f} x {bounds[1]:.3f} x {bounds[2]:.3f} m; "
          f"{triangles:,} triangles; {len(meshes)} meshes / {primitives} primitives / 8 materials")
    return [root, turret_node, barrel_node, *meshes]


def export_tank(output, objects):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    # Conservative unshared-loop estimate plus the already packed PNG payloads.
    mesh_bytes = sum(len(o.data.loops) * 36 for o in objects if o.type == "MESH")
    texture_bytes = sum(len(i.packed_file.data) for i in bpy.data.images if i.packed_file)
    assert mesh_bytes + texture_bytes < 10_000_000, "Estimated GLB exceeds 10 MB"
    result = bpy.ops.export_scene.gltf(
        filepath=str(output), export_format="GLB", use_selection=True,
        export_yup=True, export_apply=True, export_texcoords=True, export_normals=True,
        export_materials="EXPORT", export_image_format="AUTO", export_animations=False,
        export_cameras=False, export_lights=False, export_extras=True,
    )
    assert result == {"FINISHED"} and 100_000 < output.stat().st_size < 10_000_000
    data = output.read_bytes()
    magic, version, total = struct.unpack_from("<4sII", data)
    chunk_size, chunk_type = struct.unpack_from("<II", data, 12)
    assert magic == b"glTF" and version == 2 and total == len(data) and chunk_type == 0x4E4F534A
    document = json.loads(data[20:20 + chunk_size])
    assert not document.get("cameras") and "KHR_lights_punctual" not in document.get("extensionsUsed", [])
    assert len(document.get("meshes", [])) == 5
    names = {node.get("name") for node in document["nodes"]}
    assert {"LasherTank", "Lasher_Turret", "Lasher_Barrel"} <= names
    exported_materials = document["materials"]
    assert len(exported_materials) == len(SURFACES)
    for material in exported_materials:
        pbr = material["pbrMetallicRoughness"]
        base = document["textures"][pbr["baseColorTexture"]["index"]]["source"]
        packed = document["textures"][pbr["metallicRoughnessTexture"]["index"]]["source"]
        assert base != packed, f"Missing distinct PBR maps for {material['name']}"
    assert sum("emissiveTexture" in m for m in exported_materials) == 2
    assert len(document.get("images", [])) >= 2
    assert all("bufferView" in image and "uri" not in image for image in document["images"])
    assert all("uri" not in buffer for buffer in document["buffers"])
    print(f"GLB: {output} ({len(data) / 1_000_000:.2f} MB, textures embedded)")


def studio(preview):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE_NEXT"
    scene.render.resolution_x, scene.render.resolution_y = 1200, 900
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.render.film_transparent = False
    scene.render.filepath = str(preview)
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = 0.45
    scene.eevee.taa_render_samples = 128
    scene.eevee.use_raytracing = True
    scene.eevee.fast_gi_method = "AMBIENT_OCCLUSION"
    scene.eevee.fast_gi_quality = 1.0
    scene.eevee.fast_gi_ray_count = 8
    scene.eevee.fast_gi_step_count = 32
    scene.world = bpy.data.worlds.new("Studio ambient")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.22, 0.25, 0.29, 1)
    scene.world.node_tree.nodes["Background"].inputs[1].default_value = 0.45
    bpy.ops.mesh.primitive_plane_add(size=200, location=(0, 0, -0.007))
    ground = bpy.context.object
    ground.name = "STUDIO_Ground_NOT_EXPORTED"
    material = bpy.data.materials.new("Studio neutral ground")
    material.use_nodes = True
    shader = material.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (0.155, 0.165, 0.173, 1)
    shader.inputs["Roughness"].default_value = 0.82
    ground.data.materials.append(material)
    for name, position, energy, size, color in (
        ("Key", (-3.6, 4.5, 6.5), 1450, 4.5, (1.0, 0.90, 0.74)),
        ("Fill", (4.5, 2.4, 4.2), 1000, 4.0, (0.80, 0.88, 1.0)),
        ("Rim", (0.8, -4.0, 5.2), 1800, 3.5, (1.0, 0.97, 0.89)),
    ):
        light = bpy.data.lights.new(f"STUDIO_{name}", "AREA")
        light.energy, light.shape, light.size, light.color = energy, "DISK", size, color
        light.use_shadow = True
        obj = bpy.data.objects.new(light.name, light)
        scene.collection.objects.link(obj)
        obj.location = position
        obj.rotation_euler = (Vector((0, 0.15, 0.65)) - obj.location).to_track_quat("-Z", "Y").to_euler()
    camera = bpy.data.cameras.new("STUDIO_Camera_NOT_EXPORTED")
    camera.type, camera.ortho_scale, camera.lens = "ORTHO", 6.0, 48
    obj = bpy.data.objects.new(camera.name, camera)
    scene.collection.objects.link(obj)
    obj.location = (5.1, 6.8, 4.8)
    obj.rotation_euler = (Vector((0, 0.36, 0.70)) - obj.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = obj
    bpy.ops.render.render(write_still=True)
    assert preview.is_file() and preview.stat().st_size > 10000
    print(f"Preview (requires visual inspection): {preview}")


def main():
    parser = argparse.ArgumentParser(description="Build a reference-proportioned Mental Omega Lasher tank.")
    parser.add_argument("--output", default="assets/rts/lasher.glb")
    parser.add_argument("--preview", default="target/lasher_preview.png")
    parser.add_argument("--no-preview", action="store_true", help="Export without rendering a Blender preview")
    parser.add_argument("--save-blend", action="store_true", help="Save editable studio under project target/ only")
    arguments = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    args = parser.parse_args(arguments)
    output = output_path(args.output, ".glb")
    preview = output_path(args.preview, ".png")
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0
    materials = make_materials()
    objects = build_tank(materials)
    export_tank(output, objects)
    if not args.no_preview:
        studio(preview)
    if args.save_blend:
        blend = output_path(str(ROOT / "target" / f"{output.stem}.blend"), ".blend")
        bpy.ops.wm.save_as_mainfile(filepath=str(blend))
        print(f"Editable studio: {blend}")


if __name__ == "__main__":
    main()
