//! Name, vendor and model of found devices.

use bacnet_types::enums::{ObjectType, PropertyIdentifier};
use bacnet_types::primitives::{ObjectIdentifier, PropertyValue};

use super::Details;
use crate::connection::{Client, ReadError, read_value};
use crate::present::value_kind_text;
use crate::waiting::is_timeout;

pub(super) async fn device_details(client: &Client, instance: u32) -> Details {
    let mut details = Details {
        unanswered: true,
        ..Details::default()
    };
    let read = |property| read_text(client, instance, property);
    for (property, field) in [
        (PropertyIdentifier::OBJECT_NAME, &mut details.name),
        (PropertyIdentifier::VENDOR_NAME, &mut details.vendor),
        (PropertyIdentifier::MODEL_NAME, &mut details.model),
    ] {
        match read(property).await {
            Ok(text) => {
                *field = Some(text);
                details.unanswered = false;
            }
            Err(failed) => {
                details.unanswered &= failed.unanswered;
                details.error.get_or_insert(failed.reason);
            }
        }
    }
    details
}

async fn read_text(
    client: &Client,
    instance: u32,
    property: PropertyIdentifier,
) -> Result<String, Failed> {
    let answered = |reason: String| Failed {
        reason,
        unanswered: false,
    };
    let device = ObjectIdentifier::new(ObjectType::DEVICE, instance)
        .map_err(|error| answered(error.to_string()))?;
    match read_value(client, instance, device, property, None).await {
        Ok(PropertyValue::CharacterString(text)) => Ok(text),
        Ok(other) => Err(answered(format!(
            "the device answered {}, not a text",
            value_kind_text(&other)
        ))),
        Err(error) => Err(Failed {
            unanswered: matches!(&error, ReadError::Request(error) if is_timeout(error)),
            reason: error.to_string(),
        }),
    }
}

/// Why a text was not read, and whether that is because no answer came.
struct Failed {
    reason: String,
    unanswered: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::Address;
    use crate::connection::{self, Endpoint};
    use crate::waiting::{Timing, Timings};
    use std::net::{Ipv4Addr, UdpSocket};

    /// What the search says of a device that answers none of the requests for its texts.
    #[tokio::test]
    async fn a_device_that_answers_no_request_is_marked_unanswered() {
        const DEVICE: u32 = 2705;
        let deaf = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let std::net::SocketAddr::V4(address) = deaf.local_addr().unwrap() else {
            panic!("bound to an IPv4 address");
        };
        let endpoint = Endpoint {
            interface: Ipv4Addr::LOCALHOST,
            broadcast: Ipv4Addr::new(127, 255, 255, 255),
            port: 0,
            bbmd: None,
        };
        let timings = Timings {
            search: Timing {
                timeout_ms: Some(500),
                retries: Some(0),
            },
            ..Timings::default()
        };
        let connection = connection::open(&endpoint, timings).await.unwrap();
        connection
            .client
            .add_device(DEVICE, &Address::Ip(address).mac())
            .await
            .unwrap();

        let details = device_details(&connection.client, DEVICE).await;

        connection.close().await.unwrap();
        assert!(details.unanswered, "{}", details.error.unwrap_or_default());
    }
}
