// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What programs ask reaches Smithay through here. One thing is heard on the
//! way: what is written in a field for text. Smithay tells of a field only when
//! it is switched on, and Qt switches it on for every window, with a field or
//! without one, and says what is written there once a person is in it.

use crate::wm::Wm;
use smithay::{
    reexports::{
        wayland_protocols::wp::text_input::zv3::server::zwp_text_input_v3::{Request, ZwpTextInputV3},
        wayland_server::{Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, backend::ClientId},
    },
    wayland::{Dispatch2, GlobalDispatch2},
};
use std::any::Any;

/// What a request says about a field for text.
enum Said {
    /// Nothing.
    Nothing,
    /// What is written in it.
    Kind,
    /// All that was said is true from now on.
    Done,
}

/// Read a request of any program.
fn said(request: &dyn Any) -> Said {
    match request.downcast_ref() {
        Some(Request::SetContentType { .. }) => Said::Kind,
        Some(Request::Commit) => Said::Done,
        _ => Said::Nothing,
    }
}

impl<I, U> Dispatch<I, U> for Wm
where
    I: Resource + 'static,
    I::Request: 'static,
    U: Dispatch2<I, Self>,
{
    fn request(
        state: &mut Self,
        client: &Client,
        resource: &I,
        request: I::Request,
        data: &U,
        display: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let said = said(&request);
        data.request(state, client, resource, request, display, init);
        let field = (resource as &dyn Any).downcast_ref::<ZwpTextInputV3>();
        match (said, field) {
            (Said::Kind, Some(field)) => state.hears_kind(field),
            (Said::Done, Some(field)) => state.hears_field(field),
            _ => {}
        }
    }

    fn destroyed(state: &mut Self, client: ClientId, resource: &I, data: &U) {
        data.destroyed(state, client, resource);
    }
}

impl<I, U> GlobalDispatch<I, U> for Wm
where
    I: Resource,
    U: GlobalDispatch2<I, Self>,
{
    fn bind(
        state: &mut Self,
        display: &DisplayHandle,
        client: &Client,
        resource: New<I>,
        data: &U,
        init: &mut DataInit<'_, Self>,
    ) {
        data.bind(state, display, client, resource, init);
    }

    fn can_view(client: Client, data: &U) -> bool {
        data.can_view(&client)
    }
}
