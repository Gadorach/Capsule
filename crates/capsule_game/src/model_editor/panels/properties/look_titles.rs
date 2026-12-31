use capsule_model::material::{
    AlphaCombine, BlendMode, ColourCombine, ColourSource, Comparison, DepthTest, DrawTurn, LayerTarget,
    TextureCoordinates,
};
use capsule_model::mesh::FaceCulling;
use capsule_model::texture::TextureWrap;

/// Name of the text of how a material is mixed with what is behind it.
pub(super) const fn blend_title(blend: BlendMode) -> &'static str {
    match blend {
        BlendMode::Opaque => "blend_opaque",
        BlendMode::Alpha => "blend_alpha",
        BlendMode::Additive => "blend_additive",
        BlendMode::Sum => "blend_sum",
        BlendMode::Subtract => "blend_subtract",
        BlendMode::Multiply => "blend_multiply",
        BlendMode::MultiplyAlpha => "blend_multiply_alpha",
        BlendMode::Shade => "blend_shade",
        BlendMode::Darken => "blend_darken",
        BlendMode::Exclusion => "blend_exclusion",
        BlendMode::Unseen => "blend_unseen",
    }
}

/// Name of the text of where a colour comes from.
pub(super) const fn source_title(source: ColourSource) -> &'static str {
    match source {
        ColourSource::Material => "material",
        ColourSource::Vertex => "vertices",
        ColourSource::Both => "both",
    }
}

/// Name of the text of where a surface has to be to be drawn.
pub(super) const fn depth_title(depth: DepthTest) -> &'static str {
    match depth {
        DepthTest::InFront => "in_front",
        DepthTest::Behind => "behind",
        DepthTest::Anywhere => "anywhere",
    }
}

/// Name of the text of when a surface is drawn.
pub(super) const fn turn_title(turn: DrawTurn) -> &'static str {
    match turn {
        DrawTurn::First => "turn_first",
        DrawTurn::Middle => "turn_middle",
        DrawTurn::Last => "turn_last",
    }
}

/// The sign of a comparison, or the name of its text.
pub(super) const fn comparison_title(comparison: Comparison) -> &'static str {
    match comparison {
        Comparison::Never => "never",
        Comparison::Less => "less",
        Comparison::Equal => "equal",
        Comparison::LessOrEqual => "less_or_equal",
        Comparison::Greater => "greater",
        Comparison::NotEqual => "not_equal",
        Comparison::GreaterOrEqual => "greater_or_equal",
        Comparison::Always => "always",
    }
}

/// Name of the text of which side of a surface is left out.
pub(super) const fn culling_title(culling: FaceCulling) -> &'static str {
    match culling {
        FaceCulling::None => "nothing",
        FaceCulling::Front => "front_side",
        FaceCulling::Back => "back_side",
    }
}

/// Name of the text of how an image is laid.
pub(super) const fn coordinates_title(coordinates: TextureCoordinates) -> &'static str {
    match coordinates {
        TextureCoordinates::Surface => "surface",
        TextureCoordinates::Reflection => "reflection",
    }
}

/// Name of the text of what an image shows outside its edges.
pub(super) const fn wrap_title(wrap: TextureWrap) -> &'static str {
    match wrap {
        TextureWrap::Clamp => "wrap_clamp",
        TextureWrap::Repeat => "wrap_repeat",
        TextureWrap::Mirror => "wrap_mirror",
    }
}

/// Name of the text of what an image changes.
pub(super) const fn target_title(target: LayerTarget) -> &'static str {
    match target {
        LayerTarget::Diffuse => "colour",
        LayerTarget::Specular => "shine",
        LayerTarget::Final => "final_colour",
    }
}

/// Name of the text of how the colours of an image join those below.
pub(super) const fn colour_combine_title(combine: ColourCombine) -> &'static str {
    match combine {
        ColourCombine::Keep => "combine_keep",
        ColourCombine::AlphaMask => "combine_mask",
        ColourCombine::ChannelMask => "combine_channels",
        ColourCombine::Blend => "combine_blend",
        ColourCombine::Multiply => "combine_multiply",
        ColourCombine::Replace => "combine_replace",
        ColourCombine::Add => "combine_add",
        ColourCombine::Subtract => "combine_subtract",
    }
}

/// Name of the text of how the opacity of an image joins the one below.
pub(super) const fn alpha_combine_title(combine: AlphaCombine) -> &'static str {
    match combine {
        AlphaCombine::Keep => "combine_keep",
        AlphaCombine::AlphaMask => "combine_mask",
        AlphaCombine::Blend => "combine_blend",
        AlphaCombine::Multiply => "combine_multiply",
        AlphaCombine::Replace => "combine_replace",
        AlphaCombine::Add => "combine_add",
        AlphaCombine::Subtract => "combine_subtract",
    }
}
