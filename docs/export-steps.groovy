// Run in Manage Jenkins > Script Console; save the output as jenkins-steps.json.
import groovy.json.JsonOutput
import jenkins.model.Jenkins
import org.jenkinsci.plugins.structs.SymbolLookup
import org.jenkinsci.plugins.structs.describable.*
import org.jenkinsci.plugins.workflow.steps.StepDescriptor
import org.jenkinsci.plugins.workflow.cps.GlobalVariable

def j = Jenkins.get()
def pluginOf = { Class c -> j.pluginManager.whichPlugin(c)?.shortName ?: 'core' }
def symbolsOf = { Class c -> SymbolLookup.getSymbolValue(c) as List }

// A fixed vocabulary, not Java class names: the format is shared with other tools.
def atomic = { Class c ->
    if (c == String || c == Character || c == Character.TYPE) return [type: 'string']
    if (c == Boolean || c == Boolean.TYPE) return [type: 'boolean']
    if ([Integer, Long, Short, Byte, Integer.TYPE, Long.TYPE, Short.TYPE, Byte.TYPE].contains(c)) return [type: 'integer']
    if (Number.isAssignableFrom(c) || c == Double.TYPE || c == Float.TYPE) return [type: 'number']
    return [type: 'unknown', class: c.name]
}
def paramsOf
def typeOf
typeOf = { ParameterType t, int depth ->
    if (t instanceof AtomicType) return atomic(t.type)
    if (t instanceof EnumType) return [type: 'enum', values: t.values as List]
    if (t instanceof ArrayType) return [type: 'list', of: typeOf(t.elementType, depth)]
    if (t instanceof HomogeneousObjectType) {
        def r = [type: 'object', class: t.schemaType.type.name]
        if (depth > 0) r.params = paramsOf(t.schemaType, depth - 1)
        return r
    }
    if (t instanceof HeterogeneousObjectType) {
        return [type: 'choice', of: t.types.values().collect { m ->
            def syms = symbolsOf(m.type)
            def o = [name: syms ? syms[0] : null, class: m.type.name]
            if (syms.size() > 1) o.aliases = syms.drop(1)
            o
        }.sort { it.class }]
    }
    return [type: 'unknown']
}
paramsOf = { DescribableModel m, int depth ->
    m.parameters.collectEntries { p ->
        def e = typeOf(p.type, depth)
        if (p.required) e.required = true
        if (p.deprecated) e.deprecated = true
        [(p.name): e]
    }
}
def model = { Class c -> try { DescribableModel.of(c) } catch (Throwable e) { null } }

def steps = []
StepDescriptor.all().each { d ->
    def m = model(d.clazz)
    def s = [name: d.functionName, plugin: pluginOf(d.clazz)]
    if (d.takesImplicitBlockArgument()) s.block = true
    if (d.isAdvanced()) s.advanced = true
    // parallel takes a map of branches and has no data-bound model.
    if (d.functionName == 'parallel') s.params = [failFast: [type: 'boolean']]
    else if (m == null) s.params_unknown = true
    else s.params = paramsOf(m, 2)
    steps << s
    // Symbols run through a metastep, e.g. junit via step(), are called like steps.
    if (d.isMetaStep() && m != null && m.parameters.size() == 1) {
        def p = m.parameters.iterator().next()
        if (p.required && p.type instanceof HeterogeneousObjectType) {
            p.type.types.values().each { dm ->
                def syms = symbolsOf(dm.type)
                if (syms) {
                    def ms = [name: syms[0], plugin: pluginOf(dm.type), via: d.functionName, params: paramsOf(dm, 2)]
                    if (syms.size() > 1) ms.aliases = syms.drop(1)
                    if (d.takesImplicitBlockArgument()) ms.block = true
                    steps << ms
                }
            }
        }
    }
}

def out = [
    format: 'jenkins-lint-steps',
    version: 1,
    jenkins: Jenkins.VERSION,
    plugins: j.pluginManager.plugins.findAll { it.active }.collectEntries { [(it.shortName): it.version] }.sort(),
    globals: GlobalVariable.forJob(null).collect { it.name }.sort(),
    steps: steps.sort { a, b -> a.name <=> b.name ?: (a.plugin ?: '') <=> (b.plugin ?: '') },
]
println JsonOutput.prettyPrint(JsonOutput.toJson(out))
return null
