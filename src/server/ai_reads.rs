//! What the AI reads over MCP goes into the page (docs/concept-ai-activity.md, 2.2): a value or
//! another property of a point into the device's last reading, which the page, the problems and
//! the exports show; a whole object list read from the device object into its object list, as the
//! page's own reading of it does. A refusal fills nothing, and one element of a list is no list.

use bacnet_types::enums::{ObjectType, PropertyIdentifier};
use bacnet_types::primitives::{ObjectIdentifier, PropertyValue};

use super::session::AppState;
use crate::activity::{self, Source};
use crate::object_list;

/// Takes in what the running task read of `property` of `object` on `device`, if it is the AI's.
pub(super) fn take(
    state: &AppState,
    device: u32,
    object: ObjectIdentifier,
    property: PropertyIdentifier,
    values: &[PropertyValue],
) {
    if activity::source() != Source::Ai || values.is_empty() {
        return;
    }
    if object.object_type() == ObjectType::DEVICE && property == PropertyIdentifier::OBJECT_LIST {
        let objects = values
            .iter()
            .filter_map(|value| match value {
                PropertyValue::ObjectIdentifier(listed) => Some(*listed),
                _ => None,
            })
            .collect();
        super::object_lists::settle(state, device, object_list::whole(objects, false), None);
        return;
    }
    if let Some(point) = crate::locked(&state.readings)
        .get_mut(&device)
        .and_then(|points| points.iter_mut().find(|point| point.object == object))
    {
        point.take_read(property, values);
    }
}
