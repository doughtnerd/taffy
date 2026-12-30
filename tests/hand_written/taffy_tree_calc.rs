//! `calc()` values stored in a `TaffyTree`. Expected layouts are Chrome's.
#[cfg(feature = "calc")]
mod taffy_tree_calc {
    use taffy::prelude::*;
    use taffy::{BoxSizing, compute_leaf_layout, compute_leaf_layout_with_calc};

    /// `calc(percent% + px)`
    fn lin(percent: f32, px: f32) -> impl FnMut(f32) -> f32 + Clone + 'static {
        move |basis| basis * percent / 100.0 + px
    }

    fn sized(width: Dimension, height: Dimension) -> Style {
        Style { size: Size { width, height }, ..Default::default() }
    }

    fn rect<T>(tree: &TaffyTree<T>, node: NodeId) -> [f32; 4] {
        let l = tree.layout(node).unwrap();
        [l.location.x, l.location.y, l.size.width, l.size.height]
    }

    #[test]
    fn size_margin_padding_and_gap() {
        let mut t: TaffyTree = TaffyTree::new();
        let width = t.new_calc(lin(50.0, -12.0)).into();
        let margin = t.new_calc(lin(10.0, -10.0)).into();
        let padding = t.new_calc(lin(5.0, 2.0));
        let gap = t.new_calc(lin(5.0, -5.0));
        let a =
            t.new_leaf(Style { margin: Rect { left: margin, ..Rect::zero() }, ..sized(width, length(10.0)) }).unwrap();
        let b = t.new_leaf(sized(length(20.0), length(10.0))).unwrap();
        let row = t
            .new_with_children(
                Style {
                    padding: Rect { left: padding, ..Rect::zero() },
                    gap: Size { width: gap, height: zero() },
                    align_items: AlignItems::FLEX_START,
                    ..sized(percent(1.0), length(100.0))
                },
                &[a, b],
            )
            .unwrap();
        let root = t.new_with_children(sized(length(400.0), length(100.0)), &[row]).unwrap();
        t.compute_layout(root, Size::MAX_CONTENT).unwrap();
        assert_eq!(rect(&t, a), [50.0, 0.0, 177.0, 10.0]);
        assert_eq!(rect(&t, b), [241.0, 0.0, 20.0, 10.0]);
    }

    #[test]
    fn a_calc_acts_as_auto_against_an_indefinite_basis() {
        let mut t: TaffyTree = TaffyTree::new();
        let inner = t.new_leaf(sized(auto(), length(30.0))).unwrap();
        let without_fallback = t.new_calc(lin(50.0, 10.0));
        let with_fallback = t.new_calc_with_fallback(lin(50.0, 10.0), 15.0);
        let child = t.new_with_children(sized(length(20.0), auto()), &[inner]).unwrap();
        let root_style = Style { flex_direction: FlexDirection::Column, ..sized(length(400.0), auto()) };
        let root = t.new_with_children(root_style, &[child]).unwrap();
        for height in [without_fallback, with_fallback] {
            t.set_style(child, sized(length(20.0), height.into())).unwrap();
            t.compute_layout(root, Size::MAX_CONTENT).unwrap();
            assert_eq!(rect(&t, child), [0.0, 0.0, 20.0, 30.0]);
        }
    }

    #[test]
    fn a_calculated_max_height_bounds_flex_growth() {
        let mut t: TaffyTree = TaffyTree::new();
        let max_height = t.new_calc_with_fallback(|basis| (basis * 0.05).min(30.0), 30.0).into();
        let content = t.new_leaf(sized(length(20.0), length(60.0))).unwrap();
        let stretched = t.new_leaf(Style::default()).unwrap();
        let viewport = t
            .new_with_children(
                Style {
                    flex_grow: 1.0,
                    min_size: Size { width: auto(), height: length(0.0) },
                    max_size: Size { width: auto(), height: max_height },
                    ..sized(length(20.0), auto())
                },
                &[content, stretched],
            )
            .unwrap();
        let sibling = t.new_leaf(Style { flex_shrink: 0.0, ..sized(length(20.0), length(20.0)) }).unwrap();
        let root = t.new_with_children(Style::default(), &[viewport, sibling]).unwrap();
        for (height, expected) in [(Some(400.0), 20.0), (Some(800.0), 30.0), (None, 30.0), (Some(0.0), 0.0)] {
            t.set_style(
                root,
                Style { flex_direction: FlexDirection::Column, ..sized(length(100.0), height.map_or(auto(), length)) },
            )
            .unwrap();
            t.compute_layout(root, Size::MAX_CONTENT).unwrap();
            assert_eq!(rect(&t, viewport)[3], expected, "basis {height:?}");
            assert_eq!(rect(&t, sibling)[1], expected, "basis {height:?}");
            assert_eq!(rect(&t, stretched)[3], expected, "basis {height:?}");
        }

        t.set_style(root, Style { flex_direction: FlexDirection::Column, ..sized(length(100.0), auto()) }).unwrap();
        let mut style = t.style(viewport).unwrap().clone();
        style.max_size.height = percent(0.05);
        t.set_style(viewport, style).unwrap();
        t.compute_layout(root, Size::MAX_CONTENT).unwrap();
        assert_eq!(rect(&t, viewport)[3], 4.0);
        assert_eq!(rect(&t, stretched)[3], 4.0);
    }

    #[test]
    fn stretch_preserves_the_fallback_in_an_indefinite_row() {
        let mut t: TaffyTree = TaffyTree::new();
        let max_height = t.new_calc_with_fallback(|basis| basis * 0.05, 30.0).into();
        let limited =
            t.new_leaf(Style { max_size: Size { width: auto(), height: max_height }, ..Default::default() }).unwrap();
        let tall = t.new_leaf(sized(length(20.0), length(100.0))).unwrap();
        let row = t.new_with_children(Style::default(), &[limited, tall]).unwrap();
        let root = t
            .new_with_children(Style { flex_direction: FlexDirection::Column, ..sized(length(100.0), auto()) }, &[row])
            .unwrap();
        t.compute_layout(root, Size::MAX_CONTENT).unwrap();
        assert_eq!(rect(&t, row)[3], 100.0);
        assert_eq!(rect(&t, limited)[3], 30.0);
    }

    #[cfg(feature = "grid")]
    #[test]
    fn a_grid_viewport_keeps_the_height_assigned_by_its_flex_parent() {
        let mut t: TaffyTree = TaffyTree::new();
        let max_height = t.new_calc_with_fallback(|basis| (basis * 0.05).min(30.0), 30.0).into();
        let tall = t.new_leaf(sized(length(20.0), length(60.0))).unwrap();
        let viewport = t
            .new_with_children(
                Style {
                    display: Display::Grid,
                    flex_grow: 1.0,
                    min_size: Size { width: auto(), height: length(0.0) },
                    max_size: Size { width: auto(), height: max_height },
                    ..Default::default()
                },
                &[tall],
            )
            .unwrap();
        let sibling = t.new_leaf(sized(length(20.0), length(20.0))).unwrap();
        let root = t
            .new_with_children(
                Style { flex_direction: FlexDirection::Column, ..sized(length(100.0), auto()) },
                &[viewport, sibling],
            )
            .unwrap();
        t.compute_layout(root, Size::MAX_CONTENT).unwrap();
        assert_eq!(rect(&t, root)[3], 50.0);
        assert_eq!(rect(&t, viewport)[3], 30.0);
        assert_eq!(rect(&t, sibling)[1], 30.0);
    }

    #[test]
    fn a_calculated_max_keeps_the_other_axis_from_replacing_it_through_aspect_ratio() {
        let mut t: TaffyTree = TaffyTree::new();
        let calculated = t.new_calc_with_fallback(|_| 30.0, 30.0).into();
        let tall = t.new_leaf(sized(length(20.0), length(60.0))).unwrap();
        let viewport = t.new_with_children(Style::default(), &[tall]).unwrap();
        let sibling = t.new_leaf(sized(length(20.0), length(20.0))).unwrap();
        let root = t
            .new_with_children(
                Style { flex_direction: FlexDirection::Column, ..sized(length(100.0), auto()) },
                &[viewport, sibling],
            )
            .unwrap();

        for display in [
            Display::Flex,
            #[cfg(feature = "grid")]
            Display::Grid,
        ] {
            for height in [length(30.0), calculated] {
                t.set_style(
                    viewport,
                    Style {
                        display,
                        aspect_ratio: Some(2.0),
                        flex_grow: 1.0,
                        min_size: Size { width: auto(), height: length(0.0) },
                        max_size: Size { width: length(15.0), height },
                        ..Default::default()
                    },
                )
                .unwrap();
                t.compute_layout(root, Size::MAX_CONTENT).unwrap();
                assert_eq!(rect(&t, viewport)[2..], [15.0, 30.0], "{display:?}, {height:?}");
                assert_eq!(rect(&t, sibling)[1], 30.0, "{display:?}, {height:?}");
                assert_eq!(rect(&t, root)[3], 50.0, "{display:?}, {height:?}");
            }
        }
    }

    #[test]
    fn a_fallback_does_not_remove_an_aspect_ratio_bound_with_a_definite_basis() {
        let mut t: TaffyTree = TaffyTree::new();
        let ordinary = t.new_calc(|_| 30.0).into();
        let with_fallback = t.new_calc_with_fallback(|_| 30.0, 9.0).into();
        let content = t.new_leaf(sized(length(20.0), length(60.0))).unwrap();
        let viewport = t.new_with_children(Style::default(), &[content]).unwrap();
        let sibling = t.new_leaf(sized(length(20.0), length(20.0))).unwrap();
        let root = t.new_with_children(sized(length(200.0), length(80.0)), &[viewport, sibling]).unwrap();

        for display in [
            Display::Flex,
            #[cfg(feature = "grid")]
            Display::Grid,
        ] {
            for width in [length(30.0), ordinary, with_fallback] {
                t.set_style(
                    viewport,
                    Style {
                        display,
                        aspect_ratio: Some(2.0),
                        max_size: Size { width, height: auto() },
                        ..Default::default()
                    },
                )
                .unwrap();
                t.compute_layout(root, Size::MAX_CONTENT).unwrap();
                assert_eq!(rect(&t, viewport)[2..], [30.0, 15.0], "{display:?}, {width:?}");
                assert_eq!(rect(&t, sibling)[0], 30.0, "{display:?}, {width:?}");
            }
        }
    }

    #[test]
    fn a_calculated_max_matches_an_absolute_limit_across_parent_bases() {
        let mut t: TaffyTree = TaffyTree::new();
        let calc = t.new_calc_with_fallback(|basis| (basis * 0.05).min(30.0), 30.0).into();
        let content = t.new_leaf(sized(length(20.0), length(60.0))).unwrap();
        let viewport = t.new_with_children(Style::default(), &[content]).unwrap();
        let sibling = t.new_leaf(Style { flex_shrink: 0.0, ..sized(length(20.0), length(20.0)) }).unwrap();
        let root = t.new_with_children(Style::default(), &[viewport, sibling]).unwrap();

        for (basis, expected) in [(Some(400.0), 20.0), (Some(800.0), 30.0), (Some(0.0), 0.0), (None, 30.0)] {
            t.set_style(
                root,
                Style { flex_direction: FlexDirection::Column, ..sized(length(100.0), basis.map_or(auto(), length)) },
            )
            .unwrap();
            for display in [
                Display::Flex,
                #[cfg(feature = "grid")]
                Display::Grid,
            ] {
                for aspect_ratio in [None, Some(2.0)] {
                    for height in [length(expected), calc] {
                        t.set_style(
                            viewport,
                            Style {
                                display,
                                aspect_ratio,
                                flex_grow: 1.0,
                                min_size: Size { width: auto(), height: length(0.0) },
                                max_size: Size { width: auto(), height },
                                ..Default::default()
                            },
                        )
                        .unwrap();
                        t.compute_layout(root, Size::MAX_CONTENT).unwrap();
                        let context = (basis, display, aspect_ratio, height);
                        assert_eq!(rect(&t, viewport)[3], expected, "{context:?}");
                        assert_eq!(rect(&t, sibling)[1], expected, "{context:?}");
                    }
                }
            }
        }
    }

    #[cfg(feature = "grid")]
    #[test]
    fn a_calculated_grid_item_max_uses_its_cell_as_the_basis() {
        let mut t: TaffyTree = TaffyTree::new();
        let max_height = t.new_calc_with_fallback(|basis| (basis * 0.05).min(30.0), 30.0).into();
        let child =
            t.new_leaf(Style { max_size: Size { width: auto(), height: max_height }, ..Default::default() }).unwrap();
        let root = t
            .new_with_children(
                Style {
                    display: Display::Grid,
                    grid_template_rows: vec![length(100.0), length(300.0)],
                    ..sized(length(100.0), length(400.0))
                },
                &[child],
            )
            .unwrap();
        t.compute_layout(root, Size::MAX_CONTENT).unwrap();
        assert_eq!(rect(&t, child)[3], 5.0);
    }

    #[test]
    fn a_measured_leaf_can_resolve_a_max_without_a_basis() {
        let mut t: TaffyTree = TaffyTree::new();
        let max_height = t.new_calc_with_fallback(|basis| basis * 0.05, 30.0).into();
        let leaf =
            t.new_leaf(Style { max_size: Size { width: auto(), height: max_height }, ..Default::default() }).unwrap();
        t.compute_layout_with_measure_and_calc(leaf, Size::MAX_CONTENT, |inputs, _, _, style, calc| {
            assert_eq!(inputs.parent_size.height, None);
            let measure = |_, _| Size { width: 20.0, height: 60.0 };
            let result = compute_leaf_layout_with_calc(
                inputs,
                style,
                |handle, basis| calc.resolve_max_size(handle, basis),
                measure,
            );
            assert_eq!(result.size.height, 30.0);
            result
        })
        .unwrap();
        assert_eq!(rect(&t, leaf)[3], 30.0);
    }

    #[cfg(feature = "grid")]
    #[test]
    fn grid_tracks() {
        let mut t: TaffyTree = TaffyTree::new();
        let first = t.new_calc(lin(25.0, 10.0)).into();
        let min = t.new_calc(lin(10.0, 5.0)).into();
        let kids = [t.new_leaf(Style::default()).unwrap(), t.new_leaf(Style::default()).unwrap()];
        let root = t
            .new_with_children(
                Style {
                    display: Display::Grid,
                    grid_template_columns: vec![GridTemplateComponent::Single(first), minmax(min, fr(1.0))],
                    ..sized(length(400.0), length(100.0))
                },
                &kids,
            )
            .unwrap();
        t.compute_layout(root, Size::MAX_CONTENT).unwrap();
        assert_eq!(rect(&t, kids[0]), [0.0, 0.0, 110.0, 100.0]);
        assert_eq!(rect(&t, kids[1]), [110.0, 0.0, 290.0, 100.0]);
    }

    #[test]
    fn measured_leaf_padding() {
        let mut t: TaffyTree<Size<f32>> = TaffyTree::new();
        let left = t.new_calc(lin(10.0, 2.0));
        let top = t.new_calc(lin(5.0, -4.0));
        let style = Style {
            box_sizing: BoxSizing::ContentBox,
            padding: Rect { left, top, ..Rect::zero() },
            ..sized(length(50.0), length(20.0))
        };
        let leaf = t.new_leaf_with_context(style, Size { width: 50.0, height: 20.0 }).unwrap();
        let root_style = Style { align_items: AlignItems::FLEX_START, ..sized(length(400.0), length(300.0)) };
        let root = t.new_with_children(root_style, &[leaf]).unwrap();
        t.compute_layout_with_measure_and_calc(root, Size::MAX_CONTENT, |inputs, _, size, style, calc| {
            let measure = |_, _| size.copied().unwrap_or(Size::ZERO);
            compute_leaf_layout(inputs, style, |handle, basis| calc.resolve(handle, basis), measure)
        })
        .unwrap();
        assert_eq!(rect(&t, leaf)[2..], [92.0, 36.0]);
    }

    #[test]
    fn removed_values_resolve_to_zero() {
        let mut t: TaffyTree = TaffyTree::new();
        let width: Dimension = t.new_calc(lin(50.0, -10.0)).into();
        let a = t.new_leaf(sized(width, length(10.0))).unwrap();
        let root = t.new_with_children(sized(length(200.0), length(100.0)), &[a]).unwrap();
        t.compute_layout(root, Size::MAX_CONTENT).unwrap();
        assert_eq!(rect(&t, a)[2], 90.0);
        assert!(t.remove_calc(width.into_raw()));
        assert!(!t.remove_calc(width.into_raw()));
        t.mark_dirty(a).unwrap();
        t.compute_layout(root, Size::MAX_CONTENT).unwrap();
        assert_eq!(rect(&t, a)[2], 0.0);
    }
}
