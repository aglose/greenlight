package a

private object Hidden {
    @HandleEvent
    fun onTick() { if (!SkyBlockUtils.inSkyBlock) return }
}

object Shown {
    @HandleEvent(onlyOnSkyblock = true, onlyOnIsland = IslandType.GARDEN)
    fun onTick(event: Event) {
        if (!SkyBlockUtils.inSkyBlock) return
        if (!IslandType.GARDEN.isInIsland()) return
        if (!IslandType.X.isInIsland()) return
        if (!GardenApi.inGarden()) return
        if (!RiftApi.inRift()) return
        if (!DungeonApi.inDungeon()) return
        if (!KuudraApi.inKuudra) return
        if (!isInIsland) { return }
        if (!IslandType.X.isInIsland()) { return }
        if (a) b else return
    }

    @HandleEvent
    private fun fine(event: Event) = if (!SkyBlockUtils.inSkyBlock) return else Unit

    @HandleEvent(onlyOnIsland = IslandType.GARDEN)
    fun `other`() {
        run { if (!SkyBlockUtils.inSkyBlock || a) return }
    }

    @HandleEvent(eventType = X::class, onlyOnSkyblock = true)
    internal fun noBody()
}
