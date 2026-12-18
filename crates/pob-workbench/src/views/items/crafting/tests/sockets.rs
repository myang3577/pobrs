use pob_app::SocketLimits;

use crate::views::items::crafting::sockets::{
    can_add_socket, colored_indexes, format_socket_counts, format_sockets, has_link_box,
    linked_to_next, parse_sockets, socket_counts, with_color, with_link, with_new_socket,
};

fn limits(selectable: u32, abyssal: u32) -> SocketLimits {
    SocketLimits {
        selectable,
        abyssal,
        new_color: "B".to_owned(),
    }
}

#[test]
fn reads_and_writes_linked_groups() {
    let sockets = parse_sockets("r-G-B b");
    assert_eq!(format_sockets(&sockets), "R-G-B B");
    assert!(linked_to_next(&sockets, 0));
    assert!(!linked_to_next(&sockets, 2));
    assert_eq!(format_sockets(&with_color(&sockets, 1, "W")), "R-W-B B");
}

#[test]
fn links_and_unlinks_the_next_socket() {
    let sockets = parse_sockets("R-G-B B");
    assert_eq!(format_sockets(&with_link(&sockets, 2, true)), "R-G-B-B");
    assert_eq!(format_sockets(&with_link(&sockets, 0, false)), "R G-B B");
    assert_eq!(format_sockets(&with_link(&sockets, 0, true)), "R-G-B B");
}

#[test]
fn shows_the_linked_sockets_of_the_base_and_no_plus_at_its_socket_limit() {
    let sockets = parse_sockets("R-G");
    assert_eq!(colored_indexes(&sockets, 2), [0, 1]);
    assert!(has_link_box(&sockets, 0, 2));
    assert!(!has_link_box(&sockets, 1, 2));
    assert!(!can_add_socket(&sockets, &limits(2, 0)));
}

#[test]
fn adds_a_socket_of_the_base_colour_below_the_limit() {
    let sockets = parse_sockets("R-G");
    assert!(can_add_socket(&sockets, &limits(3, 0)));
    assert_eq!(
        format_sockets(&with_new_socket(&sockets, &limits(3, 0))),
        "R-G B"
    );
}

#[test]
fn adds_a_socket_before_the_abyssal_sockets_which_have_no_colour_box() {
    let sockets = parse_sockets("R A");
    assert_eq!(colored_indexes(&sockets, 2), [0]);
    assert!(!has_link_box(&sockets, 0, 2));
    assert!(can_add_socket(&sockets, &limits(2, 1)));
    assert_eq!(
        format_sockets(&with_new_socket(&sockets, &limits(2, 1))),
        "R B A"
    );
}

#[test]
fn counts_and_writes_poe2_rune_and_jewel_sockets() {
    assert_eq!(socket_counts("S s J"), (2, 1));
    assert_eq!(format_socket_counts(2, 1), "S S J");
    assert_eq!(format_socket_counts(0, 0), "");
}
