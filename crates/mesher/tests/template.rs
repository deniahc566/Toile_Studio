//! The pieces of the T-shirt template (v2 ticket 01) mesh at the default edge length, at S to XL.

use std::collections::BTreeMap;

use toile_engine::{Command, DesignNames, DesignSize, Engine};
use toile_mesher::{MeshInput, mesh, mesh_inputs};

#[test]
fn the_t_shirt_pieces_mesh() {
    for size in ["S", "M", "L", "XL"] {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject { name: "T".into() })
            .unwrap();
        engine
            .apply(Command::AddDesign {
                template: "t-shirt".into(),
                size: DesignSize::Chart {
                    chart: "vn-women".into(),
                    size: size.into(),
                },
                options: BTreeMap::new(),
                names: DesignNames {
                    design: "T-shirt".into(),
                    fabric: "Jersey".into(),
                    pieces: BTreeMap::new(),
                },
            })
            .unwrap();
        for piece in engine.pieces() {
            let input = MeshInput::from_piece(piece);
            let result = mesh(&input);
            assert!(
                result.is_ok(),
                "{size} {}: {:?}",
                piece.name(),
                result.err()
            );
        }
        // With the seams' edge counts: both sides of a seam get the same.
        for (id, input) in mesh_inputs(&engine) {
            let result = mesh(&input);
            let name = engine.piece(id).unwrap().name().to_owned();
            assert!(
                result.is_ok(),
                "{size} {name} with seams: {:?}",
                result.err()
            );
        }
    }
}
