package dev.greenlight.intellij

import com.intellij.codeInsight.intention.IntentionAction
import com.intellij.execution.configurations.GeneralCommandLine
import com.intellij.execution.process.CapturingProcessHandler
import com.intellij.lang.annotation.AnnotationHolder
import com.intellij.lang.annotation.ExternalAnnotator
import com.intellij.lang.annotation.HighlightSeverity
import com.intellij.openapi.editor.Document
import com.intellij.openapi.editor.Editor
import com.intellij.openapi.fileEditor.FileDocumentManager
import com.intellij.openapi.project.Project
import com.intellij.openapi.util.TextRange
import com.intellij.psi.PsiFile
import java.io.File

data class GreenlightInput(
    val projectRoot: String,
    val filePath: String,
    val document: Document,
)

data class GreenlightFinding(
    val line: Int,
    val col: Int,
    val severity: String,
    val rule: String,
    val message: String,
)

/**
 * Universal IntelliJ Platform ExternalAnnotator that runs `greenlight check --format json`
 * on the active Kotlin or XML file. Works in Android Studio, IntelliJ IDEA Community, and
 * IntelliJ IDEA Ultimate without depending on `com.intellij.modules.ultimate`.
 */
class GreenlightExternalAnnotator : ExternalAnnotator<GreenlightInput, List<GreenlightFinding>>() {

    override fun collectInformation(file: PsiFile, editor: Editor, hasErrors: Boolean): GreenlightInput? {
        val vFile = file.virtualFile ?: return null
        val ext = vFile.extension?.lowercase() ?: return null
        if (ext != "kt" && ext != "kts" && ext != "xml") return null
        val root = file.project.basePath ?: vFile.parent?.path ?: return null
        return GreenlightInput(root, vFile.path, editor.document)
    }

    override fun doAnnotate(info: GreenlightInput?): List<GreenlightFinding> {
        info ?: return emptyList()
        val bin = System.getenv("GREENLIGHT_BIN")?.takeIf { it.isNotBlank() } ?: "greenlight"
        val cmd = GeneralCommandLine(
            bin,
            "check",
            "--format",
            "json",
            "--no-types",
            "--root",
            info.projectRoot,
            info.filePath,
        ).withWorkDirectory(File(info.projectRoot))
        val out = try {
            CapturingProcessHandler(cmd).runProcess(10_000)
        } catch (_: Exception) {
            return emptyList()
        }
        if (out.exitCode != 0 && out.exitCode != 1) return emptyList()
        return parseFindings(out.stdout)
    }

    override fun apply(file: PsiFile, findings: List<GreenlightFinding>?, holder: AnnotationHolder) {
        val list = findings ?: return
        val doc = FileDocumentManager.getInstance().getDocument(file.virtualFile ?: return) ?: return
        val lineCount = doc.lineCount
        for (f in list) {
            val lineIdx = (f.line - 1).coerceIn(0, (lineCount - 1).coerceAtLeast(0))
            val start = (doc.getLineStartOffset(lineIdx) + (f.col - 1).coerceAtLeast(0))
                .coerceAtMost(doc.getLineEndOffset(lineIdx))
            val end = doc.getLineEndOffset(lineIdx).coerceAtLeast(start)
            val sev = when (f.severity) {
                "error" -> HighlightSeverity.ERROR
                "warning" -> HighlightSeverity.WARNING
                else -> HighlightSeverity.WEAK_WARNING
            }
            val builder = holder.newAnnotation(sev, "[${f.rule}] ${f.message}")
                .range(TextRange(start, end))
            if (file.virtualFile != null) {
                builder.withFix(GreenlightFixAllIntention(file.virtualFile.path))
            }
            builder.create()
        }
    }

    private fun parseFindings(json: String): List<GreenlightFinding> {
        val out = mutableListOf<GreenlightFinding>()
        // Lightweight regex extraction for flat finding objects so the plugin needs zero JSON dependencies.
        val objRe = Regex("""\{[^{}]*"rule"\s*:\s*"([^"]+)"[^{}]*\}""")
        val lineRe = Regex(""""line"\s*:\s*(\d+)""")
        val colRe = Regex(""""col"\s*:\s*(\d+)""")
        val sevRe = Regex(""""severity"\s*:\s*"([^"]+)"""")
        val msgRe = Regex(""""message"\s*:\s*"((?:[^"\\]|\\.)*)"""")
        for (m in objRe.findAll(json)) {
            val chunk = m.value
            val rule = m.groupValues[1]
            val line = lineRe.find(chunk)?.groupValues?.get(1)?.toIntOrNull() ?: 1
            val col = colRe.find(chunk)?.groupValues?.get(1)?.toIntOrNull() ?: 1
            val sev = sevRe.find(chunk)?.groupValues?.get(1) ?: "warning"
            val msg = msgRe.find(chunk)?.groupValues?.get(1)
                ?.replace("\\\"", "\"")
                ?.replace("\\n", " ")
                ?.replace("\\\\", "\\")
                ?: rule
            out.add(GreenlightFinding(line, col, sev, rule, msg))
        }
        return out
    }
}

private class GreenlightFixAllIntention(private val filePath: String) : IntentionAction {
    override fun getText(): String = "Fix all auto-fixable issues with greenlight"
    override fun getFamilyName(): String = "greenlight"
    override fun isAvailable(project: Project, editor: Editor?, file: PsiFile?): Boolean = true
    override fun startInWriteAction(): Boolean = false

    override fun invoke(project: Project, editor: Editor?, file: PsiFile?) {
        FileDocumentManager.getInstance().saveAllDocuments()
        val bin = System.getenv("GREENLIGHT_BIN")?.takeIf { it.isNotBlank() } ?: "greenlight"
        val root = project.basePath ?: File(filePath).parent ?: return
        val cmd = GeneralCommandLine(bin, "fix", "--all", "--root", root, filePath)
            .withWorkDirectory(File(root))
        try {
            CapturingProcessHandler(cmd).runProcess(15_000)
            file?.virtualFile?.refresh(false, false)
        } catch (_: Exception) {
            // Best-effort quick fix.
        }
    }
}
