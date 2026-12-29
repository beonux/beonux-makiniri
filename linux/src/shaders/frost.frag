// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// One of the two passes of a Gaussian blur: along a row, or down a column.

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;

#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

// From one point of the picture to the next in the direction of this pass,
// and half a point both ways: past it the picture would begin again.
uniform vec2 next;
uniform vec2 rim;

varying vec2 v_coords;

// How soft: 5 points of the small picture.
const float SOFT = 5.0;

void main() {
    vec3 sum = vec3(0.0);
    float weights = 0.0;
    for (int n = -12; n <= 12; n++) {
        float far = float(n);
        float weight = exp(-far * far / (2.0 * SOFT * SOFT));
        sum += texture2D(tex, clamp(v_coords + next * far, rim, 1.0 - rim)).rgb * weight;
        weights += weight;
    }
    gl_FragColor = vec4(sum / weights, 1.0) * alpha;
}
