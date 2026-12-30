package io.github.nyulb.furl

import android.content.Context
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxWithConstraintsScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.text.NumberFormat

/** 105.6 MB, counted like in the app for the PC. */
fun size(bytes: Long): String {
    var x = bytes.toDouble()
    var unit = 0
    while (x >= 999.95 && unit < 5) { x /= 1024; unit += 1 }
    val digits = if (unit == 0) 0 else if (x >= 99.95) 0 else 1
    return number(x, digits) + "\u00a0" + listOf("B", "KB", "MB", "GB", "TB", "PB")[unit]
}
fun number(x: Double, digits: Int): String =
    NumberFormat.getInstance().apply { minimumFractionDigits = digits; maximumFractionDigits = digits }.format(x)
fun percent(n: Int): String = NumberFormat.getPercentInstance().format(n / 100.0)
fun count(n: Int): String = NumberFormat.getIntegerInstance().format(n)
@Composable fun filesText(n: Int) = pluralStringResource(R.plurals.files, n, count(n))
/** 1.3 s, 0:42, 1:02:03 */
fun duration(context: Context, seconds: Double) = when {
    seconds < 60 -> context.getString(R.string.seconds, number(seconds, if (seconds < 10) 1 else 0))
    else -> clock(seconds)
}
fun clock(seconds: Double): String {
    val s = seconds.toLong()
    return if (s < 3600) "%d:%02d".format(s / 60, s % 60) else "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60)
}

private val shape = RoundedCornerShape(12.dp)
@Composable
fun MainButton(text: String, icon: ImageVector?, modifier: Modifier = Modifier, enabled: Boolean = true, onClick: () -> Unit) =
    Button(onClick, modifier.heightIn(min = 52.dp), enabled, shape = shape, contentPadding = PaddingValues(12.dp, 8.dp), colors = ButtonDefaults.buttonColors(LocalColors.current.accent, LocalColors.current.onAccent)) { Label(text, icon) }
@Composable
fun IconSideButton(what: String, icon: ImageVector, enabled: Boolean, onClick: () -> Unit) = LocalColors.current.let { c ->
    OutlinedButton(onClick, Modifier.size(52.dp), enabled, shape = shape, contentPadding = PaddingValues(0.dp), border = BorderStroke(1.dp, c.line), colors = ButtonDefaults.outlinedButtonColors(c.surface2, c.text1)) { Icon(icon, what, Modifier.size(22.dp)) }
}
@Composable
fun SideButton(text: String, icon: ImageVector?, modifier: Modifier = Modifier, onClick: () -> Unit) = LocalColors.current.let { c ->
    OutlinedButton(onClick, modifier.heightIn(min = 52.dp), shape = shape, contentPadding = PaddingValues(12.dp, 8.dp), border = BorderStroke(1.dp, c.line), colors = ButtonDefaults.outlinedButtonColors(c.surface2, c.text1)) { Label(text, icon) }
}
@Composable
private fun RowScope.Label(text: String, icon: ImageVector?) {
    // large letters need the room
    if (icon != null && LocalDensity.current.fontScale < 1.2f) {
        Icon(icon, null, Modifier.size(20.dp))
        Spacer(Modifier.width(8.dp))
    }
    Text(text, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
}

@Composable
fun MessageDialog(text: String, close: () -> Unit) = AlertDialog(
    close, confirmButton = { TextButton(close) { Text(stringResource(R.string.ok)) } }, text = { Text(text) }, containerColor = LocalColors.current.surface1,
)

@Composable
fun PasswordDialog(question: Question, close: () -> Unit, open: (String) -> Unit) {
    val field = remember(question) { TextFieldState() }
    val focus = remember { FocusRequester() }
    val go = { if (field.text.isNotEmpty()) open(field.text.toString()) }
    AlertDialog(
        close,
        confirmButton = { TextButton(go, enabled = field.text.isNotEmpty()) { Text(stringResource(R.string.open)) } },
        dismissButton = { TextButton(close) { Text(stringResource(R.string.cancel)) } },
        icon = { Icon(Icons.Lock, null) },
        title = { Text(stringResource(R.string.protected_name, question.name), maxLines = 2, overflow = TextOverflow.Ellipsis) },
        text = {
            Column {
                OutlinedSecureTextField(
                    field, Modifier.fillMaxWidth().focusRequester(focus), label = { Text(stringResource(R.string.password)) }, isError = question.wrong,
                    supportingText = if (question.wrong) ({ Text(stringResource(R.string.wrong_password)) }) else null,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done), onKeyboardAction = { go() },
                )
            }
        },
        containerColor = LocalColors.current.surface1,
    )
    LaunchedEffect(question) { focus.requestFocus() }
}

/** For what cannot be taken back without more ado. */
@Composable
fun AskDialog(ask: Ask, close: () -> Unit) = LocalColors.current.let { c ->
    AlertDialog(
        close,
        confirmButton = { TextButton({ close(); ask.go() }) { Text(ask.yes, color = if (ask.danger) c.bad else c.accent, fontWeight = FontWeight.SemiBold) } },
        dismissButton = { TextButton(close) { Text(stringResource(R.string.cancel)) } },
        title = { Text(ask.title, maxLines = 4, overflow = TextOverflow.Ellipsis, fontSize = 20.sp, lineHeight = 26.sp) }, text = { Text(ask.note) }, containerColor = c.surface1,
    )
}

/** Where things go, above the button that sends them there. */
@Composable
fun PlaceRow(settings: Settings, choose: () -> Unit) = LocalColors.current.let { c ->
    var open by remember { mutableStateOf(false) }
    Box {
        Row(
            Modifier.clip(shape).clickable(role = Role.Button) { open = true }.heightIn(min = 44.dp).padding(horizontal = 8.dp, vertical = 6.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
        ) {
            Icon(Icons.Folder, null, Modifier.size(18.dp), c.text2)
            Text(stringResource(R.string.goes_to, settings.place.label), Modifier.weight(1f, false), color = c.text2, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
            Icon(Icons.Down, null, Modifier.size(14.dp), c.text3)
        }
        DropdownMenu(open, { open = false }, containerColor = c.surface2) {
            for (place in settings.places) DropdownMenuItem(
                { Text(place.label, color = c.text1, maxLines = 1, overflow = TextOverflow.MiddleEllipsis) }, { open = false; settings.place = place },
                leadingIcon = { if (place.tree == settings.place.tree) Icon(Icons.Check, null, Modifier.size(18.dp), c.accent) },
            )
            HorizontalDivider(color = c.line)
            DropdownMenuItem({ Text(stringResource(R.string.other_folder), color = c.text1) }, { open = false; choose() }, leadingIcon = { Icon(Icons.Add, null, Modifier.size(18.dp), c.text2) })
        }
    }
}

/** Whether there is room for two columns: on a tablet, or on a phone that lies on its side. */
val BoxWithConstraintsScope.isWide get() = maxWidth >= 840.dp || (maxHeight < 480.dp && maxWidth >= 600.dp)

/** One above the other, or side by side on a phone that lies on its side. */
@Composable
fun TwoParts(first: @Composable (Modifier) -> Unit, second: @Composable ColumnScope.() -> Unit) = BoxWithConstraints(Modifier.fillMaxSize().safeDrawingPadding()) {
    if (maxHeight >= 480.dp) Column(horizontalAlignment = Alignment.CenterHorizontally) {
        first(Modifier.fillMaxWidth().weight(1f))
        second()
    } else Row(verticalAlignment = Alignment.CenterVertically) {
        first(Modifier.weight(1f).fillMaxHeight())
        Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally, content = second)
    }
}

/** Nothing moves for people who have switched that off. */
@Composable
fun motion(): Boolean {
    val context = LocalContext.current
    return remember { android.provider.Settings.Global.getFloat(context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) > 0 }
}
