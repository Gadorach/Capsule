// The sky behind the story and its clouds.

// Shows them on a layer, from a scene of the story.
fn new_story_clouds(screen, layer, scene) {
    let settings = screen.definitions("tables").story_clouds;
    put(layer.fitted("stretched"), scene, settings.back.piece, settings.back.place);
    let clouds = [];
    for place in settings.places {
        clouds.push(#{ x: place[0], actor: put(layer, scene, settings.cloud, place) });
    }
    #{ settings: settings, clouds: clouds }
}

// Moves the clouds, which `this` is, from a side of the picture to the other whatever its shape is.
fn clouds_update(screen) {
    let spread = screen.spread[0];
    for cloud in this.clouds {
        cloud.x -= this.settings.wind / spread;
        if cloud.x < this.settings.left {
            cloud.x = this.settings.right;
        }
        cloud.actor.x = cloud.x * spread;
    }
}
