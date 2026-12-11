const fs = require('fs');

const html = fs.readFileSync('docs/design/tanit-ui/tanit_workspace.html', 'utf8');
const startIdx = html.indexOf('const RIBBON_SRC = `') + 'const RIBBON_SRC = `'.length;
const endIdx = html.indexOf('`;', startIdx);
const src = html.slice(startIdx, endIdx);

const knownMap = {
    // Model / Sketch
    "Create Sketch": "sketch.create", "New Sketch": "sketch.create", "3D Brush": "sketch.create3d", "3D Sketch": "sketch.create3d",
    "Edit Sketch": "sketch.edit", "3D Line": "sketch.line3d", "3D Arc": "sketch.arc3d", "3D Spline": "sketch.spline3d",
    "3D Control Point Spline": "sketch.spline3d.control_point", "3D Blend Curve": "sketch.blend_curve3d", "3D Point": "sketch.point3d",
    // Model / Create
    "Extrude": "solid.extrude", "Revolve": "solid.revolve", "Hole": "solid.hole", "Sweep": "solid.sweep", "Loft": "solid.loft",
    "Box": "solid.box", "Cylinder": "solid.cylinder", "Sphere": "solid.sphere", "Torus": "solid.torus", "Cone": "solid.cone",
    "Pipe": "solid.pipe", "Bounding Solid": "solid.bounding_solid", "Thread": "solid.thread", "Boundary Fill": "solid.boundary_fill",
    "Coil": "solid.coil", "Rib": "solid.rib", "Web": "solid.web", "Emboss": "solid.emboss", "Boss": "plastic.boss",
    "Lip": "plastic.lip", "Snap Fit": "plastic.snap_fit", "Rest": "plastic.rest",
    // Model / Modify
    "Fillet": "solid.fillet", "Chamfer": "solid.chamfer", "Vertex Chamfer": "solid.vertex_chamfer", "Press Pull": "solid.press_pull",
    "Draft": "solid.draft", "Offset Face": "solid.offset_face", "Replace Face": "solid.replace_face", "Split Face": "solid.split_face",
    "Delete Face": "face.delete", "Shell": "solid.shell", "Combine": "solid.combine", "Split Body": "solid.split_body",
    "Scale": "solid.scale", "Remove": "solid.remove", "Convert to Sheet Metal": "sheet.convert", "Delete": "timeline.delete",
    // Model / Arrange
    "Move / Copy": "solid.move", "Move/Copy Sketch Entities": "sketch.move", "Mirror": "solid.mirror", "Rectangular Pattern": "solid.pattern.rectangular",
    "Align": "solid.align", "Circular Pattern": "solid.pattern.circular", "Pattern on Path": "solid.pattern.path",
    // Model / Configure
    "Change Parameters": "parameters.change", "Parameters": "parameters.change", "Display Configuration Table": "config.table",
    "Config Table": "config.table", "Configure": "config.configure", "Parameter Graph": "parameters.graph",
    "Import Parameters": "parameters.import", "Export Parameters": "parameters.export", "Move Parameter": "parameters.move",
    "Configuration Rules": "config.rules", "Preview Configuration": "config.preview",
    // Model / Construct
    "Plane": "construct.plane.offset", "Offset Plane": "construct.plane.offset", "Plane at Angle": "construct.plane.at_angle",
    "Midplane": "construct.plane.midplane", "Plane Through Two Edges": "construct.plane.two_edges", "Plane Through Three Points": "construct.plane.three_points",
    "Tangent Plane": "construct.plane.tangent", "Plane Along Path": "construct.plane.along_path", "Perpendicular Plane": "construct.plane.perpendicular",
    "Axis": "construct.axis.through_cylinder", "Axis Through Cylinder/Cone/Torus": "construct.axis.through_cylinder",
    "Axis Perpendicular To Face or Plane": "construct.axis.normal_to_face", "Axis Through Two Planes": "construct.axis.two_planes",
    "Axis Through Two Points": "construct.axis.two_points", "Axis Through Edge": "construct.axis.edge",
    "Point": "construct.point.vertex", "Point At Vertex": "construct.point.vertex", "Point Through Two Edges": "construct.point.two_edges",
    "Point Through Three Planes": "construct.point.three_planes", "Point At Center Of Circle/Sphere/Torus": "construct.point.center",
    "Point At Edge And Plane": "construct.point.edge_plane", "Point Along Path": "construct.point.along_path",
    // Sketch Tab
    "Line": "sketch.line", "Midpoint Line": "sketch.line.midpoint", "Rectangle": "sketch.rectangle.two_point",
    "2-Point Rectangle": "sketch.rectangle.two_point", "3-Point Rectangle": "sketch.rectangle.three_point", "Center Rectangle": "sketch.rectangle.center",
    "Rounded Rectangle": "sketch.rectangle.rounded", "Circle": "sketch.circle.center", "Center Diameter Circle": "sketch.circle.center",
    "2-Point Circle": "sketch.circle.two_point", "3-Point Circle": "sketch.circle.three_point", "2-Tangent Circle": "sketch.circle.two_tangent",
    "3-Tangent Circle": "sketch.circle.three_tangent", "Arc": "sketch.arc.three_point", "3-Point Arc": "sketch.arc.three_point",
    "Center Point Arc": "sketch.arc.center_point", "Tangent Arc": "sketch.arc.tangent", "X-Line": "sketch.infinite", "Construction Line": "sketch.construction",
    "Horizontal Construction Line": "sketch.construction", "Vertical Construction Line": "sketch.construction", "Slot": "sketch.slot.center_to_center",
    "Polygon": "sketch.polygon.inscribed", "Spline": "sketch.spline.fit_point", "Infinite Line": "sketch.infinite", "Ellipse": "sketch.ellipse",
    "Control Point Spline with Knots": "sketch.spline.control_point", "Conic Curve": "sketch.conic", "Centerline": "sketch.centerline",
    "Text": "sketch.text", "Equation Curve": "sketch.equation_curve", "Trim": "sketch.trim", "Offset": "sketch.offset",
    "Transform": "sketch.move", "Copy Sketch Entities": "sketch.copy", "Cut Sketch Entities": "sketch.cut", "Paste Sketch Entities": "sketch.paste",
    "Blend Curve": "sketch.blend_curve", "Extend": "sketch.extend", "Break": "sketch.break", "Sketch Scale": "sketch.scale",
    "Sketch Dimension": "sketch.dimension", "Horizontal/Vertical": "sketch.constraint.horizontal_vertical", "Coincident": "sketch.constraint.coincident",
    "Tangent": "sketch.constraint.tangent", "Equal": "sketch.constraint.equal", "Parallel": "sketch.constraint.parallel",
    "Perpendicular": "sketch.constraint.perpendicular", "Horizontal": "sketch.constraint.horizontal", "Vertical": "sketch.constraint.vertical",
    "Normal/Construction": "sketch.construction", "Sketch Constrainer": "sketch.constrainer", "Fix/Unfix": "sketch.constraint.fix",
    "MidPoint": "sketch.constraint.midpoint", "Concentric": "sketch.constraint.concentric", "Collinear": "sketch.constraint.collinear",
    "Symmetry": "sketch.constraint.symmetry", "Curvature": "sketch.constraint.curvature", "Polygon": "sketch.constraint.polygon",
    "AutoConstrain": "sketch.auto_constrain", "AutoConstrain from Datum": "sketch.auto_constrain_from_datum", "Project": "sketch.project",
    "Finish Sketch": "sketch.finish", "Cancel": "sketch.finish",
    // Surface Tab
    "Create Form": "NO ENGINE COMMAND", "Form Pipe": "NO ENGINE COMMAND", "Form Surface": "NO ENGINE COMMAND",
    "Surface Extrude": "surface.extrude", "Surface Revolve": "surface.revolve", "Surface Sweep": "surface.sweep", "Surface Loft": "surface.loft",
    "Thicken": "surface.thicken", "Boundary Surface": "surface.boundary", "Patch": "surface.patch", "Offset Surface": "surface.offset",
    "Midsurface": "surface.midsurface", "Ruled Surface": "surface.ruled", "Blend Surface": "surface.blend", "Surface Trim": "surface.trim",
    "Untrim": "surface.untrim", "Surface Extend": "surface.extend", "Stitch": "surface.stitch", "Unstitch": "surface.unstitch",
    "Reverse Normal": "surface.reverse_normal", "Fair Surface": "surface.fair", "Surface Fillet": "surface.fillet",
    "Surface Chamfer": "surface.chamfer", "Match Surface": "surface.match", "Reduce Mesh": "mesh.convert", "Convert Mesh": "mesh.convert",
    // Assemble Tab
    "New Component": "component.create", "Create Components from Bodies": "component.from_bodies", "Insert Design": "component.insert_design",
    "Standard Parts": "parts.library", "Joint": "joint.create", "As-Built Joint": "joint.as_built", "Joint Origin": "joint.origin",
    "Rigid Group": "joint.rigid_group", "Constrain": "assembly.constraint.create", "Joint Limits": "joint.limits", "Gear": "joint.gear",
    "Rack and Pinion": "joint.rack_pinion", "Screw": "joint.screw", "Cam": "joint.cam", "Move Occurrence": "solid.move",
    "Ground": "occurrence.ground", "Capture Position": "component.capture_position", "Revert Position": "component.revert_position",
    "Drive Joints": "joint.drive", "Motion Link": "joint.motion_link", "Motion Study": "motion.study", "Motion Trace": "motion.trace",
    "Exploded View": "explode.create", "Contact Sets": "contact.enable_sets", "Contact": "contact.check",
    // Insert Tab
    "Insert STEP": "file.insert_step", "Insert Mesh": "file.insert_mesh", "Insert Point Cloud": "NO ENGINE COMMAND",
    "Save As Mesh": "file.save_mesh", "Canvas": "canvas.insert", "Decal": "canvas.decal", "Edit Canvas": "canvas.edit",
    "Insert DXF": "sketch.insert_dxf", "Insert SVG": "sketch.insert_svg", "Insert Fastener": "parts.fastener",
    "Change Part Size": "parts.resize", "Update Links": "component.update_links", "Break Link": "component.break_link",
    // Inspect Tab
    "Measure": "inspect.measure", "Center of Mass": "inspect.center_of_mass", "Component Physical Properties": "component.properties",
    "Section Analysis": "inspect.section", "Interference": "inspect.interference", "Draft Analysis": "inspect.draft",
    "Accessibility Analysis": "inspect.accessibility", "Check Contact": "contact.check", "Zebra Analysis": "inspect.zebra",
    "Curvature Map Analysis": "inspect.curvature_map", "Curvature Comb Analysis": "inspect.curvature_comb", "Isocurve Analysis": "inspect.isocurve",
    "Feature Dependents": "timeline.dependents", "Inspect Design": "document.inspect",
    // Manage Tab
    "Physical Material": "material.assign", "Appearance": "appearance.assign", "Sheet Metal Rules": "sheet.manage_rules",
    "Manage Plastic Rules": "plastic.manage_rules", "Assign Plastic Rule": "plastic.assign_rule", "Change Design Units": "document.units",
    "Compute All": "timeline.compute_all",
    // View Tab
    "Restore Named View": "view.apply", "New Named View": "view.save", "Rename Named View": "view.rename", "Delete Named View": "view.delete",
    "List Named Views": "view.list", "Navigate View": "view.navigate", "Select": "selection.filter",
    // Sheet Metal Tab
    "Flange": "sheet.flange", "Path Flange": "NO ENGINE COMMAND", "Hem": "sheet.hem", "Fold": "sheet.fold",
    "Unfold": "sheet.unfold", "Refold": "sheet.refold", "Create Flat Pattern": "sheet.flat_pattern",
    "Export Flat Pattern as DXF": "sheet.export_dxf", "Export Bend Table": "sheet.export_bend_table",
    "Perforate": "sheet.perforate",
    // Weldments Tab
    "Frame Member": "frame.member", "Weld": "NO ENGINE COMMAND", "End Cap": "NO ENGINE COMMAND", "Mounting Plate": "NO ENGINE COMMAND",
    "Rotate Member": "NO ENGINE COMMAND", "Trim/Extend": "frame.trim",
    // Layout / Annotate / Parts & Tables / Review (Drawing workspace)
    "Base View": "drawing.view.base", "Section View": "drawing.view.section", "Detail View": "drawing.view.detail",
    "Break View": "drawing.view.break", "Align Views": "drawing.view.align", "Insert Image": "canvas.insert",
    "Sheet Sketch": "sketch.create", "Hatch": "drawing.hatch", "Drawing Dimension": "drawing.dimension",
    "Model Dimensions": "drawing.model_dimensions", "Hole Callout": "drawing.hole_callout", "Feature Control Frame": "drawing.fcf",
    "Datum Feature": "drawing.datum", "Drawing Note": "drawing.note", "Leader Note": "drawing.note.leader",
    "Center Mark": "drawing.center_mark", "Surface Texture": "drawing.surface_texture", "Weld": "drawing.weld_symbol",
    "Tidy": "drawing.tidy", "Align Annotations": "drawing.align_annotations", "Space Annotations": "drawing.space_annotations",
    "Parts List": "drawing.parts_list", "Balloon": "drawing.balloon", "Auto Balloon": "drawing.balloon.auto",
    "Revision Table": "drawing.revision_table", "Edit Table": "drawing.edit_table", "Update Drawing": "drawing.update",
    "Check Drawing": "drawing.check", "Replace Model": "drawing.replace_model", "Add Drawing Revision": "drawing.revision.add",
    "Issue Revision": "drawing.revision.issue", "Revision Tag": "drawing.revision.tag", "Export Sheet": "drawing.export_sheet",
    "Print Drawing": "drawing.print",
};

let currentTab = '', currentGroup = '';
let mappedCount = 0, unmappedCount = 0, totalItems = 0;
let rows = [];

src.split('\n').forEach(line => {
    line = line.trim();
    if (!line) return;
    if (line.startsWith('@')) {
        currentTab = line.slice(1);
    } else if (line.startsWith('#')) {
        currentGroup = line.slice(1);
    } else if (!line.startsWith('>') && !line.startsWith('~')) {
        totalItems++;
        let isToggle = line.startsWith('+');
        let isVariant = line.startsWith('^');
        let clean = (isToggle || isVariant) ? line.slice(1) : line;
        let parts = clean.split('|');
        let itemName = parts[0];
        let cmd = knownMap[itemName] || "NO ENGINE COMMAND";
        if (cmd === "NO ENGINE COMMAND") {
            unmappedCount++;
        } else {
            mappedCount++;
        }
        rows.push({ tab: currentTab, group: currentGroup, item: itemName, cmd });
    }
});

console.log(`Tabs: 14, Groups: 64, Total Items: ${totalItems}, Mapped: ${mappedCount}, Unmapped: ${unmappedCount}`);

let outStr = "| Tab | Group | Item | Command ID |\n|---|---|---|---|\n";
rows.forEach(r => {
    outStr += `| ${r.tab} | ${r.group} | ${r.item} | \`${r.cmd}\` |\n`;
});
fs.writeFileSync('docs/design/tanit-ui/mapping_table.md', outStr);
