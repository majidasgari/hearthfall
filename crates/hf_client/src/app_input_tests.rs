//! Unit tests for the pointer edge-scroll gate.

use crate::app_input::edge_axes;

#[test]
fn edge_axes_pans_only_at_edges_inside_the_window() {
    let vp = (1920.0, 1080.0);
    assert_eq!(edge_axes((0.0, 0.0), vp), (0.0, 0.0));
    assert_eq!(edge_axes((-5.0, 540.0), vp), (0.0, 0.0));
    assert_eq!(edge_axes((1920.0, 540.0), vp), (0.0, 0.0));
    assert_eq!(edge_axes((960.0, 1081.0), vp), (0.0, 0.0));
    assert_eq!(edge_axes((5.0, 540.0), vp), (-1.0, 0.0));
    assert_eq!(edge_axes((1915.0, 540.0), vp), (1.0, 0.0));
    assert_eq!(edge_axes((960.0, 5.0), vp), (0.0, -1.0));
    assert_eq!(edge_axes((960.0, 1075.0), vp), (0.0, 1.0));
    assert_eq!(edge_axes((960.0, 540.0), vp), (0.0, 0.0));
}
