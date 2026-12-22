package com.example

import androidx.lifecycle.Lifecycle.State
import androidx.lifecycle.testing.TestLifecycleOwner
import com.other.Any2
import com.other.Ctor
import com.other.Holder
import com.other.Implemented
import com.other.Internal
import com.other.Late
import com.other.Mine
import com.other.Names
import com.other.Plain
import com.other.PrivateSet
import com.other.Single
import com.other.WithCompanion
import com.other.WithStatic
import com.other.topState as currentState
import kotlinx.coroutines.test.runTest

class Uses(private val h: Holder, private val any: Any2, private val owner: TestLifecycleOwner) {
    private var other = State.CREATED
    fun field() = runTest { h.currentState = State.STARTED }
    fun plain(p: Plain) = runTest { p.currentState = State.STARTED }
    fun privateSet(p: PrivateSet) = runTest { println(p.currentState == State.STARTED) }
    fun late(p: Late) = runTest { p.currentState = State.STARTED }
    fun ctor(p: Ctor) = runTest { p.currentState = State.STARTED }
    fun implemented(p: Implemented) = runTest { p.currentState = State.STARTED }
    fun internal(p: Internal) = runTest { p.currentState = State.STARTED }
    fun single() = runTest { Single.currentState = State.STARTED }
    fun companion() = runTest { WithCompanion.currentState = State.STARTED }
    fun static() = runTest { WithStatic.currentState = State.STARTED }
    fun imported() = runTest { currentState = State.STARTED }
    fun mine() = runTest { any.currentState = Mine.STARTED }
    fun mineBody() = runTest { any.currentState = Mine.CREATED }
    fun mineEmptyBody() = runTest { any.currentState = Mine.RESUMED }
    fun namesConst() = runTest { any.currentState = Names.STARTED }
    fun namesPlain() = runTest { any.currentState = Names.CREATED }
    fun namesField() = runTest { any.currentState = Names.RESUMED }
    fun ownerThenField() = runTest { owner.currentState = State.STARTED; h.currentState = State.STARTED }
    fun fieldThenOwner() = runTest { h.currentState = State.STARTED; owner.currentState = State.CREATED }
    fun fieldThenOther() = runTest { h.currentState = State.STARTED; h.other = State.CREATED }
    fun fieldThenCompared() = runTest { h.currentState = State.STARTED; check(h.other == State.CREATED) }
    fun fieldThenComparedOwner() = runTest { h.currentState = State.STARTED; check(owner.currentState == State.CREATED) }
    fun fieldThenPrivate() = runTest { h.currentState = State.STARTED; other = State.CREATED }
    fun applied() = runTest { h.apply { currentState = State.STARTED } }
    fun letted() = runTest { h.let { it.currentState = State.STARTED } }
    fun safe(o: Holder?) = runTest { o?.currentState = State.STARTED }
    fun inherited(o: Sub) = runTest { o.currentState = State.STARTED }
    fun smart(o: Any) = runTest { if (o is Holder) o.currentState = State.STARTED }
    fun compared() = runTest { check(h.currentState == State.STARTED) }
    fun comparedLater() = runTest { h.currentState = State.CREATED; check(h.currentState == State.CREATED) }
    fun ordered() = runTest { check(h.currentState >= State.STARTED) }
    fun swapped() = runTest { check(State.STARTED == h.currentState) }
    fun swappedAfter() = runTest { h.currentState = State.STARTED; check(State.STARTED == h.currentState) }
}

class Sub : Holder()

class InSub : Holder() {
    fun own() = runTest { currentState = State.STARTED }
    fun qualified() = runTest { this@InSub.currentState = State.STARTED }
}
