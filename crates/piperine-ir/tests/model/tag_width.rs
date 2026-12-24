//! The bytes a tag takes at each boundary of the table.

use piperine_ir::TagWidth;

#[test]
fn a_tag_takes_the_narrowest_of_1_2_4_8_and_16_bytes() {
    let widths = [0, 1, 8, 9, 16, 17, 32, 33, 64, 65].map(TagWidth::of);
    assert_eq!(widths, [0, 1, 1, 2, 2, 4, 4, 8, 8, 16]);
}
