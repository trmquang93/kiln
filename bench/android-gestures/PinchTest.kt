package io.github.trmquang93.rustcanvas.bench.gestures

import android.content.Intent
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Real two-finger pinch on an Android emulator or phone against the `gestures` example (adb `input` is
 * single-touch). The app is launched with `rustCanvasA11y`, so the card's readout ("Zoom 1.50x  Turn 0°  Taps 0")
 * is an accessibility node the test reads and pinches with UiAutomator (`UiObject2.pinchOpen/pinchClose`, which
 * injects two pointers). Screenshots go to /sdcard/Download/pinch-evidence; `bench/scripts/android-gestures-test.sh`
 * pulls them.
 */
@RunWith(AndroidJUnit4::class)
class PinchTest {
    private val inst = InstrumentationRegistry.getInstrumentation()
    private val device = UiDevice.getInstance(inst)
    private val pkg = "io.github.trmquang93.rustcanvas.bench.gestures"
    // Shared storage: the app (and its own external files dir) is uninstalled when the run ends.
    private val evidence = File("/sdcard/Download/pinch-evidence").also { it.mkdirs() }

    private fun shot(name: String) {
        device.takeScreenshot(File(evidence, "$name.png"))
    }

    private fun readout(): UiObject2 {
        // The a11y overlay is built at composition, before the first resize, and rebuilt when a frame changes: tap Row 0 (a state change) to make it current.
        val deadline = System.currentTimeMillis() + 15000
        while (System.currentTimeMillis() < deadline) {
            device.findObject(By.descStartsWith("Zoom "))?.let { return it }
            device.click(device.displayWidth / 2, device.displayHeight * 43 / 100)
            Thread.sleep(500)
        }
        throw AssertionError("no Zoom readout on screen")
    }

    private fun launch(): UiObject2 {
        device.pressHome()
        val intent = inst.context.packageManager.getLaunchIntentForPackage(pkg)!!.apply {
            addFlags(Intent.FLAG_ACTIVITY_CLEAR_TASK)
            putExtra("rustCanvasA11y", true)
        }
        inst.context.startActivity(intent)
        device.wait(Until.hasObject(By.pkg(pkg).depth(0)), 10000)
        return readout()
    }

    /** (zoom, turn, taps) from the readout's description. */
    private fun values(o: UiObject2): Triple<Double, Double, Int> {
        val nums = Regex("-?\\d+(\\.\\d+)?").findAll(o.contentDescription ?: "").map { it.value.toDouble() }.toList()
        assertEquals("readout: ${o.contentDescription}", 3, nums.size)
        return Triple(nums[0], nums[1], nums[2].toInt())
    }

    private fun waitForChange(from: String) {
        val deadline = System.currentTimeMillis() + 5000
        while (System.currentTimeMillis() < deadline) {
            if (device.findObject(By.descStartsWith("Zoom "))?.contentDescription != from) return
            Thread.sleep(100)
        }
    }

    @Test
    fun pinchOutZoomsTheCardAndPinchInShrinksIt() {
        var r = launch()
        assertEquals(1.0, values(r).first, 0.001)
        shot("1-before")
        val start = r.contentDescription
        // A frame from the middle of the gesture, taken while the two fingers are still moving.
        val during = Thread { Thread.sleep(500); shot("2-during-pinch-out") }
        during.start()
        r.pinchOpen(0.9f, 300)
        during.join()
        waitForChange(start)
        r = readout()
        val out = values(r)
        shot("3-after-pinch-out")
        assertTrue("pinch out zoomed the card: ${r.contentDescription}", out.first > 1.2)
        val mid = r.contentDescription
        r.pinchClose(0.9f, 150)
        waitForChange(mid)
        r = readout()
        shot("4-after-pinch-in")
        assertTrue("pinch in shrank it: ${r.contentDescription}", values(r).first < out.first * 0.85)
    }

    @Test
    fun scrollAndTapStillWorkThroughTheMultiTouchLoop() {
        val r = launch()
        val top = r.visibleBounds.top
        // One finger drag on the card, 160 px: the page scrolls and the readout stays on screen.
        device.swipe(device.displayWidth / 2, device.displayHeight * 3 / 10, device.displayWidth / 2, device.displayHeight * 3 / 10 - 160, 40)
        Thread.sleep(800)
        val after = readout()
        assertTrue("the page scrolled", after.visibleBounds.top < top - 60)
        assertEquals("a one finger drag did not pinch", 1.0, values(after).first, 0.001)
        shot("5-scrolled")
    }
}
