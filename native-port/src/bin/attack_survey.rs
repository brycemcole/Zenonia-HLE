use std::{fs, path::Path};
use zenonia3_native_core::animation_player::{PzaResource, PzfResource};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../build/evidence/guest-package/Payload/zenonia3.app/pc");
    let animation = PzaResource::parse(&fs::read(root.join("000.pza")).unwrap()).unwrap();
    let weapon = PzfResource::parse(&fs::read(root.join("weapon/000.pzf")).unwrap()).unwrap();
    let effect = PzfResource::parse(&fs::read(root.join("effect/000.pzf")).unwrap()).unwrap();
    for action in [2, 6, 7, 9, 10].into_iter().flat_map(|action| action * 4..action * 4 + 4) {
        println!("action {action}");
        for (frame, entry) in animation.action(action).unwrap().iter().enumerate() {
            println!(" frame {frame} pzf {} hold {} origin {},{} weapon {:?} effect {:?}", entry.image_index(), entry.hold_byte(), entry.dx(), entry.dy(), weapon.frame(entry.image_index() as usize).unwrap().pieces(), effect.frame(entry.image_index() as usize).unwrap().pieces());
        }
    }
}
