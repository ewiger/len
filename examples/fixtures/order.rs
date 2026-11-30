//! The program recorded for `OrderWritten` in examples/formal/order-states.len.
//!
//! The state of an order is part of its type. `ship` accepts only a paid
//! order, and the fields are private, so no code outside this module can make
//! an `Order<Shipped>` any other way.

pub mod orders {
    pub struct Placed;
    pub struct Paid;
    pub struct Shipped;

    pub struct Order<State> {
        id: u64,
        state: State,
    }

    impl<State> Order<State> {
        pub fn id(&self) -> u64 {
            self.id
        }

        pub fn state(&self) -> &State {
            &self.state
        }
    }

    pub fn place(id: u64) -> Order<Placed> {
        Order { id, state: Placed }
    }

    pub fn pay(order: Order<Placed>) -> Order<Paid> {
        Order { id: order.id, state: Paid }
    }

    pub fn ship(order: Order<Paid>) -> Order<Shipped> {
        Order { id: order.id, state: Shipped }
    }
}

fn main() {
    use orders::{pay, place, ship};

    let shipped = ship(pay(place(7)));
    let _: &orders::Shipped = shipped.state();
    println!("order {} shipped", shipped.id());
}
