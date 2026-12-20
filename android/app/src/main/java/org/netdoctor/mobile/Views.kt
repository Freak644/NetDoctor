package org.netdoctor.mobile

import android.content.Context
import android.graphics.*
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.widget.*

val mint = Color.rgb(94,235,199)
val ink = Color.rgb(10,17,27)
val paper = Color.rgb(238,245,252)
val muted = Color.rgb(161,181,200)
val amber = Color.rgb(255,194,111)
val panel = Color.rgb(21,33,48)
fun Context.dp(i: Int) = (i * resources.displayMetrics.density + .5f).toInt()
fun Context.round(fill:Int, radius:Int = 19) = GradientDrawable().apply {
    setColor(fill)
    cornerRadius = dp(radius).toFloat()
}
fun Context.stack(horizontal:Boolean = false) = LinearLayout(this).apply {
    orientation = if(horizontal) LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
    gravity = Gravity.CENTER_VERTICAL
}
fun LinearLayout.insert(child:View, top:Int = 0, weight:Float = 0f, left:Int = 0, height:Int = -2) {
    val w = if(weight > 0f) 0 else if(orientation == LinearLayout.VERTICAL) -1 else -2
    addView(child,LinearLayout.LayoutParams(w,if(height>0) context.dp(height) else height,weight).apply{
        topMargin = context.dp(top)
        leftMargin = context.dp(left)
    })
}
fun Context.label(value:String, size:Int = 14, color:Int = paper, bold:Boolean = false) =
    TextView(this).apply {
        text = value
        textSize = size.toFloat()
        setTextColor(color)
        if(bold) typeface = Typeface.DEFAULT_BOLD
        setLineSpacing(dp(2).toFloat(),1f)
    }
fun Context.action(title:String, primary:Boolean = false, click:()->Unit) = Button(this).apply {
    isAllCaps = false
    text = title
    textSize = 15f
    minHeight = dp(50)
    setTextColor(if(primary) ink else mint)
    typeface = Typeface.DEFAULT_BOLD
    background = round(if(primary) mint else Color.rgb(31,49,65),14)
    setOnClickListener { click() }
}
fun LinearLayout.card(block:LinearLayout.()->Unit) {
    val box = context.stack()
    val pad = context.dp(18)
    box.setPadding(pad,pad,pad,pad)
    box.background = context.round(panel)
    box.block()
    insert(box,14)
}
fun LinearLayout.fact(key:String,value:String,color:Int = paper) {
    val row = context.stack(true)
    row.insert(context.label(key,14,muted),weight=1f)
    row.insert(context.label(value,14,color,true))
    insert(row,13)
}

// Samples are ordered left to right. A missing result breaks the line.
class Trend(context:Context,private val samples:List<Long?>):View(context) {
    private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeCap = Paint.Cap.ROUND }
    override fun onDraw(canvas: Canvas) {
        val margin = context.dp(6).toFloat()
        val h = height - margin*2
        pen.strokeWidth = 1f
        pen.color = Color.rgb(52,71,91)
        for(i in 0..3) {
            val y = margin + i*h/3
            canvas.drawLine(0f,y,width.toFloat(),y,pen)
        }
        val peak = (samples.filterNotNull().maxOrNull() ?: 1).coerceAtLeast(1)
        pen.strokeWidth = context.dp(2).toFloat()
        pen.color = mint
        var previous:PointF? = null
        samples.forEachIndexed { i, ms ->
            if(ms == null) previous = null else {
                val x = if(samples.size == 1) width/2f else margin+i*(width-2*margin)/(samples.size-1)
                val y = height-margin-h*ms/peak
                previous?.let { canvas.drawLine(it.x,it.y,x,y,pen) }
                canvas.drawCircle(x,y,context.dp(3).toFloat(),pen)
                previous = PointF(x,y)
            }
        }
    }
}
