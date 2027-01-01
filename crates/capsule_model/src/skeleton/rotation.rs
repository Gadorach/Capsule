//! Match the operation order of glam 0.34's desktop SSE2 rotations.
//! A joint can aim a projectile, so even the last bit matters in lockstep.
use glam::Quat;

/// Compose two joint rotations with the same rounding on ARM and desktop.
#[inline]
#[must_use]
pub fn compose(a: Quat, b: Quat) -> Quat {
    #[cfg(target_feature = "sse2")]
    {
        a * b
    }
    #[cfg(not(target_feature = "sse2"))]
    {
        paired(a, b)
    }
}

pub(super) fn blend(a: Quat, b: Quat, amount: f32) -> Quat {
    #[cfg(target_feature = "sse2")]
    {
        a.slerp(b, amount)
    }
    #[cfg(not(target_feature = "sse2"))]
    {
        interpolate(a, b, amount)
    }
}

#[cfg(any(not(target_feature = "sse2"), test))]
fn paired(a: Quat, b: Quat) -> Quat {
    Quat::from_xyzw(
        (a.w * b.x + a.x * b.w) + (a.y * b.z - a.z * b.y),
        (a.w * b.y - a.x * b.z) + (a.y * b.w + a.z * b.x),
        (a.w * b.z + a.x * b.y) + (a.z * b.w - a.y * b.x),
        (a.w * b.w - a.x * b.x) + (-a.y * b.y - a.z * b.z),
    )
}

// DirectXMath minimax coefficients used by glam's acos_approx and m128_sin.
// The shortest path only needs angles between zero and pi/2.
#[cfg(any(not(target_feature = "sse2"), test))]
fn interpolate(a: Quat, mut b: Quat, t: f32) -> Quat {
    use glam::Vec4;
    fn dot(a: Vec4, b: Vec4) -> f32 {
        let p = a * b;
        (p.x + p.z) + (p.y + p.w)
    }
    fn sine(angle: f32) -> f32 {
        let z = angle * angle;
        let mut p = -2.3889859e-8;
        for k in [2.7525562e-6, -0.00019840874, 0.008333331, -0.16666667, 1.] {
            p = p * z + k;
        }
        p * angle
    }
    let a = Vec4::from(a);
    let cos = dot(a, b.into());
    if cos < 0. {
        b = -b;
    }
    let b = Vec4::from(b);
    let x = cos.abs();
    if x > 1. - f32::EPSILON {
        let v = a * (1. - t) + b * t;
        return Quat::from_vec4(v / libm::sqrtf(dot(v, v)));
    }
    let mut p = -0.0012624911;
    for k in [
        0.00667009,
        -0.017088126,
        0.03089188,
        -0.050174303,
        0.08897899,
        -0.2145988,
        1.5707963,
    ] {
        p = p * x + k;
    }
    let angle = p * libm::sqrtf(1. - x);
    Quat::from_vec4((a * sine(angle * (1. - t)) + b * sine(angle * t)) / sine(angle))
}

#[cfg(all(test, target_feature = "sse2"))]
#[test]
fn scalar_joint_math_matches_desktop_sse2() {
    let rotation = |x: f32| Quat::from_euler(glam::EulerRot::ZYX, x * 0.013, x * 0.57, x * 0.032);
    for i in 0..4096 {
        let (a, b) = (rotation(i as f32), rotation((i * 771 % 4096) as f32));
        assert_eq!(paired(a, b), a * b);
        let t = (i % 77) as f32 / 76.;
        for end in [a, -a, b] {
            assert_eq!(interpolate(a, end, t), a.slerp(end, t));
        }
    }
}
