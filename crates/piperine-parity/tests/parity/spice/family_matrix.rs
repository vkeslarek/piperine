//! The walk of a family's matrix by the tests of the family: the matrix `tests/spice/<family>/<name>`, shared out over
//! processes of `walk_matrix`; of a large matrix, its covering set.

use std::path::{Path, PathBuf};

use piperine_parity::spice::covering::CoveringSet;
use piperine_parity::spice::matrix::{CellBody, Matrix};
use piperine_parity::spice::matrix_walk::MatrixWalk;

/// The exact size of a matrix and of its covering set: a cell or a feature that is lost, or added unseen, fails.
pub(super) struct Pinned {
    /// The cells of the matrix that have a twin.
    pub(super) cells: usize,
    /// The features of its cases.
    pub(super) features: usize,
    /// The cells walked: those of the cases the covering set keeps.
    pub(super) walked: usize,
}

/// The matrices of the families, each walked by the program `walk_matrix` cargo built beside the tests.
pub(super) struct FamilyMatrix;

impl FamilyMatrix {
    /// The walk of the matrix `name` of `family` against ngspice-47.
    pub(super) fn walk(family: &str, name: &str) -> MatrixWalk {
        let matrix = format!("{family}/{name}");
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice").join(&matrix);
        MatrixWalk::new(Path::new(env!("CARGO_BIN_EXE_walk_matrix")), &matrix, &directory).expect("the matrix is complete")
    }

    /// The covering set of the matrix `name` of `family` walked against ngspice-47, the cases `apart`, which tests of their
    /// own walk, left out. Its sizes are exactly `pinned`, and every feature of the matrix is in a cell that passed.
    pub(super) fn covered(family: &str, name: &str, apart: &[&str], pinned: Pinned) {
        let matrices = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice");
        let directory = matrices.join(family).join(name);
        let newer: Vec<PathBuf> = Self::newer_versions(name).iter().map(|version| matrices.join(family).join(version)).collect();
        let newer: Vec<&Path> = newer.iter().map(PathBuf::as_path).collect();
        let matrix = Matrix::read(&directory).expect("the matrix");
        let cells = matrix.cells().iter().filter(|cell| matches!(&cell.body, CellBody::Twin { case, .. } if !apart.contains(&case.as_str()))).count();
        let set = CoveringSet::of(&directory, apart, &newer).unwrap_or_else(|refusal| panic!("{refusal}"));
        assert_eq!((cells, set.feature_count()), (pinned.cells, pinned.features), "the cells and the features of {family}/{name}");
        let kept = set.cases();
        let walked = Self::walk(family, name).limited_to(&kept).unwrap_or_else(|refusal| panic!("{refusal}")).walk();
        let passed = walked.reports().iter().filter(|report| report.failure.is_none()).map(|report| report.case.as_str());
        let missing = set.missing(passed);
        let (walked, comparisons) = walked.totals().unwrap_or_else(|failures| panic!("{failures}\nfeatures no passing cell holds: {}", missing.join(", ")));
        assert!(missing.is_empty(), "no cell walked holds: {}", missing.join(", "));
        assert_eq!(walked, pinned.walked, "the cells of the covering set of {family}/{name}");
        assert!(comparisons >= walked, "the matrix compared {comparisons} quantities in {walked} cells");
    }

    /// The matrices of the later versions of the model of matrix `name`, the newest first: a version repeats none of
    /// their features.
    fn newer_versions(name: &str) -> &'static [&'static str] {
        match name {
            "bsim3_v32" => &["bsim3"],
            "bsim3_v1" => &["bsim3", "bsim3_v32"],
            "bsim3_v0" => &["bsim3", "bsim3_v32", "bsim3_v1"],
            "bsim4_v7" => &["bsim4"],
            "bsim4_v6" => &["bsim4", "bsim4_v7"],
            "bsim4_v5" => &["bsim4", "bsim4_v7", "bsim4_v6"],
            "hisim_hv1" => &["hisim_hv2"],
            _ => &[],
        }
    }

    /// The number of cells and of comparisons of `walk`; every failure of it fails the test.
    pub(super) fn totals(walk: MatrixWalk) -> (usize, usize) {
        walk.walk().totals().unwrap_or_else(|failures| panic!("{failures}"))
    }
}
