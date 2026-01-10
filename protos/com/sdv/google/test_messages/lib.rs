/*
 * Copyright (C) 2026 The Android Open Source Project
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

//! Library to create and instantiate various test messages for SDV.

use protobuf::MessageField;
use sdv_proto_test_messages::nested_test_message::NestedTestMessage;
use sdv_proto_test_messages::repeated_nested_test_message::RepeatedNestedTestMessage;
use sdv_proto_test_messages::test_message::test_message::{InnerTestMessage, TestOneof};
use sdv_proto_test_messages::test_message::{Enum0123, Enum4567, TestMessage};

/// Creates a repeated nested test message.
#[tracing::instrument]
pub fn create_repeated_nested_test_message() -> RepeatedNestedTestMessage {
    let test_message_proto = TestMessage {
        d: f64::MIN,
        f: f32::MAX,
        i32: i32::MIN,
        i64: i64::MAX,
        u32: u32::MIN,
        u64: u64::MAX,
        s32: i32::MIN,
        s64: i64::MAX,
        f32: u32::MIN,
        f64: u64::MAX,
        sf32: i32::MIN,
        sf64: i64::MAX,
        b: true,
        str: "Some String Field".to_string(),
        bb: vec![0xff, 0x00, 0x01, 0xff],
        e0: Enum0123::three.into(),
        e4: Enum4567::seven.into(),
        inner: MessageField::some(InnerTestMessage {
            inner_d: f64::MAX,
            inner_f: f32::MIN,
            inner_i32: i32::MAX,
            ..Default::default()
        }),
        TestOneof: Some(TestOneof::OneofD(f64::MAX)),
        ..Default::default()
    };
    let nested_test_message_proto = NestedTestMessage {
        desc: "A description of a nested test message".to_string(),
        test_message: MessageField::some(test_message_proto),
        ..Default::default()
    };

    RepeatedNestedTestMessage {
        desc: format!("RepeatedNestedTestMessage with array size {}", 10000),
        nested_test_messages: vec![nested_test_message_proto; 10000],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use sdv_mw_rs_comms::codec::{decode, encode};
    use sdv_proto_test_messages::repeated_nested_test_message::RepeatedNestedTestMessage;

    #[test]
    fn test_encode_and_decode_creates_same_message() {
        let proto_in = crate::create_repeated_nested_test_message();
        let byte_code = encode::<RepeatedNestedTestMessage>(&proto_in).unwrap();
        let proto_out = decode::<RepeatedNestedTestMessage>(&byte_code).unwrap();
        assert_eq!(proto_in, proto_out);
    }
}
