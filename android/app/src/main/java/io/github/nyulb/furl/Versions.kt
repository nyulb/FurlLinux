package io.github.nyulb.furl

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.text.DateFormat
import java.util.Date

fun moment(time: Long): String = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(time))

/** The states that an archive keeps, the latest one at the top. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun VersionsSheet(archive: Archive, close: () -> Unit, open: (Int) -> Unit, delete: (Native.Version) -> Unit) = LocalColors.current.let { c ->
    ModalBottomSheet(close, containerColor = c.surface1) {
        val about = archive.about
        Text(stringResource(R.string.versions), Modifier.padding(horizontal = 20.dp), color = c.text1, fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
        Text(pluralStringResource(R.plurals.versions_take, about.versions.size, count(about.versions.size), size(about.packed)), Modifier.padding(start = 20.dp, end = 20.dp, top = 2.dp, bottom = 12.dp), color = c.text2, fontSize = 13.sp)
        HorizontalDivider(color = c.line)
        LazyColumn {
            items(about.versions.asReversed(), { it.number }) { v ->
                val here = v.number == about.version
                Row(
                    Modifier.fillMaxWidth().background(if (here) c.accent.copy(alpha = 0.12f) else c.surface1).clickable { if (here) close() else open(v.number) }.heightIn(min = 64.dp).padding(start = 20.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
                    Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f)) {
                        Text(stringResource(R.string.version_number, count(v.number)) + " · " + moment(v.created), color = c.text1, fontWeight = if (here) FontWeight.SemiBold else null)
                        Text(filesText(v.files) + " · " + size(v.bytes) + " · " + stringResource(R.string.version_added, size(v.added)), color = c.text2, fontSize = 13.sp, lineHeight = 17.sp)
                    }
                    // one has to stay
                    if (about.versions.size > 1) IconButton({ delete(v) }) { Icon(Icons.Delete, stringResource(R.string.delete_this_version, count(v.number)), Modifier.size(20.dp), c.text3) }
                }
            }
        }
    }
}
