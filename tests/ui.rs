use ratatui::layout::Rect;
use vimai::ui::{centered_rect, contains_point};

#[test]
fn contains_point_inside_area() {
    let area = Rect::new(5, 3, 4, 2);
    assert!(contains_point(area, 5, 3));
    assert!(contains_point(area, 8, 4));
}

#[test]
fn contains_point_outside_area() {
    let area = Rect::new(5, 3, 4, 2);
    assert!(!contains_point(area, 9, 4));
    assert!(!contains_point(area, 8, 5));
    assert!(!contains_point(area, 4, 3));
}

#[test]
fn contains_point_boundary() {
    let area = Rect::new(10, 10, 5, 5);
    // Top-left corner
    assert!(contains_point(area, 10, 10));
    // Bottom-right edge (exclusive)
    assert!(!contains_point(area, 15, 15));
    // One inside the boundary
    assert!(contains_point(area, 14, 14));
}

#[test]
fn centered_rect_basic() {
    let rect = centered_rect(20, 10, Rect::new(0, 0, 100, 40));
    assert_eq!(rect, Rect::new(40, 15, 20, 10));
}

#[test]
fn centered_rect_full_width() {
    let area = Rect::new(0, 0, 50, 20);
    let rect = centered_rect(50, 20, area);
    assert_eq!(rect, Rect::new(0, 0, 50, 20));
}

#[test]
fn centered_rect_smaller_than_area() {
    let area = Rect::new(0, 0, 80, 24);
    let rect = centered_rect(40, 12, area);
    assert_eq!(rect.width, 40);
    assert_eq!(rect.height, 12);
    assert_eq!(rect.x, 20);
    assert_eq!(rect.y, 6);
}

