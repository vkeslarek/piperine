//! The walk of a family's matrix by the tests of the family: the matrix `tests/spice/<family>/<name>`, shared out over
//! processes of `walk_matrix`.

use std::path::Path;

use piperine_parity::spice::matrix_walk::MatrixWalk;

/// The matrices of the families, each walked by the program `walk_matrix` cargo built beside the tests.
pub(super) struct FamilyMatrix;

impl FamilyMatrix {
    /// The walk of the matrix `name` of `family` against ngspice-47.
    pub(super) fn walk(family: &str, name: &str) -> MatrixWalk {
        let matrix = format!("{family}/{name}");
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice").join(&matrix);
        MatrixWalk::new(Path::new(env!("CARGO_BIN_EXE_walk_matrix")), &matrix, &directory).expect("the matrix is complete")
    }

    /// The number of cells and of comparisons of `walk`; every failure of it fails the test.
    pub(super) fn totals(walk: MatrixWalk) -> (usize, usize) {
        walk.walk().totals().unwrap_or_else(|failures| panic!("{failures}"))
    }
}
