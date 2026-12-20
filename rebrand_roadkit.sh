#!/usr/bin/env bash
# RoadKit builder: takes a fresh SolidCraft checkout and turns it into RoadKit —
# 1. every name rebranded (SolidCraft → RoadKit, Tangency Labs → RoadKit Labs, all files and paths),
# 2. the Road ribbon wired in: the ROAD tab, the road.ribbon / road.markings commands,
#    and the road icon.
# Usage: rebrand_roadkit.sh <path-to-solidcraft-checkout> <path-to-this-repo's patch dir>
set -euo pipefail

SRC="${1:?give the SolidCraft checkout path}"
PATCH="${2:-.}"
cd "$SRC"

echo "== 1. rebrand every name in every text file =="
grep -rIl -i -e solidcraft -e "tangency-labs" -e "Tangency Labs" --exclude-dir=.git --exclude-dir=target . 2>/dev/null > /tmp/roadkit_rename_files.txt
xargs -a /tmp/roadkit_rename_files.txt -d '\n' sed -i 's/SolidCraft/RoadKit/g; s/SOLIDCRAFT/ROADKIT/g; s/solidcraft/roadkit/g; s/Solidcraft/Roadkit/g; s/Tangency Labs/RoadKit Labs/g; s/tangency-labs/roadkit-labs/g'

echo "== 2. rebrand every path =="
find . -depth \( -path ./.git -prune \) -o -iname "*solidcraft*" -print | while read -r p; do
  d=$(dirname "$p"); b=$(basename "$p")
  nb=$(echo "$b" | sed 's/solidcraft/roadkit/g; s/SolidCraft/RoadKit/g; s/SOLIDCRAFT/ROADKIT/g; s/Solidcraft/Roadkit/g')
  mv "$p" "$d/$nb"
done

echo "== 3. the Road ribbon: the engine commands =="
cp "$PATCH/road.rs" crates/engine/src/cmd/road.rs
cp "$PATCH/road.svg" crates/look/icons/design/svg/model/road.svg
sed -i 's/^fn member(s: &mut Session, p: &Value) -> Result<Value> {/pub(crate) fn member(s: \&mut Session, p: \&Value) -> Result<Value> {/' crates/engine/src/cmd/frame.rs
grep -q "pub(crate) fn member" crates/engine/src/cmd/frame.rs
python3 - <<'PYEOF'
import pathlib

# cmd/mod.rs: declare the road module and register its commands.
p = pathlib.Path("crates/engine/src/cmd/mod.rs"); s = p.read_text()
s = s.replace("#[cfg(test)]\nmod pulleys_tests;\npub(crate) mod scan_align;", "#[cfg(test)]\nmod pulleys_tests;\nmod road;\npub(crate) mod scan_align;", 1)
s = s.replace("    v.extend(frame::COMMANDS.iter());\n", "    v.extend(frame::COMMANDS.iter());\n    v.extend(road::COMMANDS.iter());\n", 1)
p.write_text(s)
assert "mod road;" in s and "road::COMMANDS.iter()" in s

# ui-egui workspace.rs: the ROAD tab — accent, specialty tab, sections, context, and the tests
# that count tabs.
p = pathlib.Path("crates/ui-egui/src/workspace.rs"); s = p.read_text()
s = s.replace(
    '    tab_style("SHEET METAL", AccentRamp::Sheet, None),\n    tab_style("WELDMENTS", AccentRamp::Main, None),\n',
    '    tab_style("SHEET METAL", AccentRamp::Sheet, None),\n    tab_style("WELDMENTS", AccentRamp::Main, None),\n    tab_style("ROAD", AccentRamp::Main, None),\n', 1)
s = s.replace(
    '&[SpecialtyTab { tab: "SHEET METAL", icon: "sheet" }, SpecialtyTab { tab: "WELDMENTS", icon: "frame_member" }];',
    '&[SpecialtyTab { tab: "SHEET METAL", icon: "sheet" }, SpecialtyTab { tab: "WELDMENTS", icon: "frame_member" }, SpecialtyTab { tab: "ROAD", icon: "road" }];', 1)
s = s.replace(
    '    Section { tab: "WELDMENTS", panel: "MODIFY", promoted: 1, ids: &["frame.rotate_member", "frame.trim"] },\n    Section { tab: "WELDMENTS", panel: "CONFIGURE", promoted: 2, ids: CONFIGURE },\n];',
    '''    Section { tab: "WELDMENTS", panel: "MODIFY", promoted: 1, ids: &["frame.rotate_member", "frame.trim"] },
    Section { tab: "WELDMENTS", panel: "CONFIGURE", promoted: 2, ids: CONFIGURE },
    // A road starts from a sketch of its centre line, or a chain of points picked on the ground.
    Section { tab: "ROAD", panel: "SKETCH", promoted: 1, ids: &["sketch.create"] },
    Section { tab: "ROAD", panel: "CREATE", promoted: 2, ids: &["road.ribbon", "road.markings"] },
    Section { tab: "ROAD", panel: "CONFIGURE", promoted: 2, ids: CONFIGURE },
];''', 1)
s = s.replace(
    '        } else if context.as_deref().is_some_and(|c| c.starts_with("frame:")) {\n            "WELDMENTS"\n',
    '''        } else if context.as_deref().is_some_and(|c| c.starts_with("frame:")) {
            // A road stays on the Road tab it was drawn from; other frame members go to Weldments.
            if app.ui.tab == "ROAD" { "ROAD" } else { "WELDMENTS" }
''', 1)
s = s.replace('let tabs: [(&str, Slots, Option<&str>); 18] = [', 'let tabs: [(&str, Slots, Option<&str>); 19] = [', 1)
s = s.replace('            ("WELDMENTS", main, None),\n            ("ASSEMBLE", main, None),', '            ("WELDMENTS", main, None),\n            ("ROAD", main, None),\n            ("ASSEMBLE", main, None),', 1)
s = s.replace(
    '        fresh.extend(["SHEET METAL", "WELDMENTS"]);\n        assert_eq!(visible_tabs(&h.app), fresh, "SHEET METAL and WELDMENTS are reachable before any sheet body or member exists");',
    '''        fresh.extend(["SHEET METAL", "WELDMENTS", "ROAD"]);
        assert_eq!(visible_tabs(&h.app), fresh, "SHEET METAL, WELDMENTS and ROAD are reachable before any sheet body, member or road exists");''', 1)
s = s.replace(
    '            ["Model", "Surface", "Assemble", "Insert", "Inspect", "Annotate", "Manage", "View", "Sheet Metal", "Weldments"]',
    '            ["Model", "Surface", "Assemble", "Insert", "Inspect", "Annotate", "Manage", "View", "Sheet Metal", "Weldments", "Road"]', 1)
p.write_text(s)
for token in ['tab_style("ROAD"', 'SpecialtyTab { tab: "ROAD", icon: "road" }', 'Section { tab: "ROAD", panel: "CREATE"', 'road.ribbon', '; 19]']:
    assert token in s, f"workspace.rs missing {token}"
print("workspace.rs wired")
PYEOF

echo "== 4. sanity =="
test -f crates/engine/src/cmd/road.rs
test -f crates/look/icons/design/svg/model/road.svg
left=$(grep -rIli "solidcraft" --exclude-dir=.git --exclude-dir=target . 2>/dev/null | grep -v -E "LICENSE-|THIRD-PARTY|NOTICE" | wc -l)
echo "leftover solidcraft files outside the licences: $left"
echo "== RoadKit rebrand complete =="
