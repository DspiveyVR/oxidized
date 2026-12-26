use core::panic;
use std::todo;
use std::vec;

/*

tuples are the only thing that need to add any types to the cont typing (for now).  return types of individual expressions are not
added to the cont typing unless they are returning into an element of a tuple.  so in a seq statement e1; e2, the return type of
e1 only matters to e2 insofar as it affects the output typing gamma1, but the e1 return type is not added to the cont typing.

FIXME:
there's a little more to the regions() metafunction than just accessing the regions.  this will be important for getting the regions
in the cont typing.  probably can forget about it for now.

FIXME:
After working on the OC part of the debugger I want to work on refactoring my types to eliminate illegal states that necessitate the
"Unexpected match" panics. Similarly for the panic on the ocsafeplace but if that's the only one then it might not be worth the refactor.

TODO:
I think add expression printing for debugger states. Will make it easier to debug.
Add some type annotations in the code at some point.

*/

use super::data_structures::*;
use crate::ast::Constant;
use crate::ast::Expression;
use crate::ast::OwnershipQualifier;
use crate::ast::ReferenceAnnotation;
use crate::debugging::debugger::StepEnvelope;
use crate::debugging::debugger::StepResult;
use crate::debugging::oc_state::OCState;
use crate::debugging::oc_state::OCTypeComputation;
use crate::debugging::oc_state::ODerefState;
use crate::debugging::oc_state::ODerefStateCapture;
use crate::debugging::oc_state::OSafePlaceState;
use crate::debugging::oc_state::OSafePlaceStateCapture;
use crate::debugging::tc_state::*;
use crate::static_analysis::auxiliary::err_if_dead;
use crate::static_analysis::auxiliary::get_unit;

impl Expression {
    pub fn typecheck(
        self,
        stack_typing: ConcreteTyping,
        continuation_typing: ConcreteTyping,
    ) -> StepResult {
        match self {
            Expression::Letrgn(..) => self.t_letrgn(stack_typing, continuation_typing),
            Expression::Sequence(..) => self.t_seq(stack_typing, continuation_typing),
            Expression::Let { .. } => self.t_let(
                stack_typing,
                continuation_typing,
                Expression::Constant(Constant::Unit),
            ), // If a let is by itself not sequenced then its basically just dead.
            Expression::Ref(..) => self.t_borrow(stack_typing, continuation_typing),
            Expression::Variable(_) | Expression::PathAccess(..) | Expression::Deref(_) => {
                Self::place_expression_usage(
                    TryInto::<PlaceExpression>::try_into(self.clone()).expect("Unexpected error"),
                    stack_typing,
                    continuation_typing,
                )
            }
            Expression::Assign(ref var, _) => {
                if let Ok(place) = TryInto::<Place>::try_into((**var).clone()) {
                    self.t_assign(place, stack_typing, continuation_typing)
                } else {
                    panic!("Unexpected error");
                }
            }
            Expression::Constant(c) => {
                let st_clone = stack_typing.clone();
                TExprState::new_obj(
                    move || {
                        let stack_typing = st_clone;

                        Ok(StepEnvelope::new_tcfn_result(
                            stack_typing,
                            Self::t_constant(&c)?,
                        ))
                    },
                    TCEnvStateCapture {
                        stack_typing,
                        continuation_typing,
                    },
                    "t_constant".to_string(),
                )
            }
            _ => panic!("Unexpected error"),
        }
    }

    // Typing
    fn t_constant(constant: &Constant) -> Result<Type, OxidizedError> {
        match constant {
            crate::ast::Constant::Unit => Ok(Type {
                variable: None,
                variant: TypeVariant::Base(BaseType::Unit),
                is_sized: Ternary::Yes,
                is_dead: Ternary::No,
            }),
            crate::ast::Constant::True => todo!(),
            crate::ast::Constant::False => todo!(),
            crate::ast::Constant::Number(_) => Ok(Type {
                variable: None,
                variant: TypeVariant::Base(BaseType::U32),
                is_sized: Ternary::Yes,
                is_dead: Ternary::No,
            }),
        }
    }

    fn place_expression_usage(
        place_expression: PlaceExpression,
        stack_typing: ConcreteTyping,
        continuation_typing: ConcreteTyping,
    ) -> StepResult {
        if let Ok(typ) =
            stack_typing.flat_compute_type(place_expression.clone(), OwnershipQualifier::Shrd)
        {
            // DISCREPANCY:
            // Rust allows copying from under a unique reference. I can't figure out if this is supposed to be allowed or not
            // in Oxide so I will assume it's not allowed. Not sure how it would work within Oxide's rules. Maybe it is impossible with the
            // standard typing rules but Rust allows it through some implicit shenanigans.

            // Actually jk i think it is supposed to be possible cause of the excl list. Idk still some of these deref cases need fixing.
            if typ.copyable() {
                Expression::t_copy(typ, stack_typing, continuation_typing, place_expression)
            } else {
                match stack_typing
                    .flat_compute_type(place_expression.clone(), OwnershipQualifier::Uniq)
                {
                    Ok(typ) => {
                        Expression::t_move(typ, stack_typing, continuation_typing, place_expression)
                    }
                    Err(err) => Err(err),
                }
            }
        } else {
            match stack_typing.flat_compute_type(place_expression.clone(), OwnershipQualifier::Uniq)
            {
                Ok(typ) => {
                    Expression::t_move(typ, stack_typing, continuation_typing, place_expression)
                }
                Err(err) => Err(err),
            }
        }
    }

    fn t_move(
        typ: Type,
        stack_typing: ConcreteTyping,
        continuation_typing: ConcreteTyping,
        place_expression: PlaceExpression,
    ) -> StepResult {
        let st_clone1 = stack_typing.clone();
        let st_clone2 = stack_typing.clone();
        let ct_clone1 = continuation_typing.clone();
        let ct_clone2 = continuation_typing.clone();
        TCheckOState::new_obj(
            move || {
                st_clone1.ownership_check(&ct_clone1, place_expression, OwnershipQualifier::Uniq)
            },
            move |_| {
                let mut stack_typing = st_clone2;
                let continuation_typing = ct_clone2;
                let typ = err_if_dead(typ)?;
                let mut return_type = typ.clone();
                return_type.variable = None;
                let mut dead_type = typ.clone();
                dead_type.is_dead = Ternary::Yes;
                stack_typing = stack_typing.set_type(typ, dead_type);

                Ok(StepEnvelope::new_tcfn_result(stack_typing, return_type))
            },
            TCEnvStateCapture {
                stack_typing,
                continuation_typing,
            },
            "t_move".to_string(),
        )
    }

    fn t_copy(
        typ: Type,
        stack_typing: ConcreteTyping,
        continuation_typing: ConcreteTyping,
        place_expression: PlaceExpression,
    ) -> StepResult {
        let st_clone1 = stack_typing.clone();
        let st_clone2 = stack_typing.clone();
        let ct_clone1 = continuation_typing.clone();
        let ct_clone2 = continuation_typing.clone();
        TCheckOState::new_obj(
            move || {
                st_clone1.ownership_check(
                    &ct_clone1,
                    place_expression,
                    OwnershipQualifier::Shrd,
                )
            },
            move |_| {
                let stack_typing = st_clone2;
                let continuation_typing = ct_clone2;
                let typ = err_if_dead(typ)?;
                let mut return_type = typ.clone();
                return_type.variable = None;

                Ok(StepEnvelope::new_tcfn_result(stack_typing, return_type))
            },
            TCEnvStateCapture {
                stack_typing,
                continuation_typing,
            },
            "t_copy".to_string(),
        )
    }

    fn t_borrow(
        self,
        stack_typing: ConcreteTyping,
        continuation_typing: ConcreteTyping,
    ) -> StepResult {
        let st_clone1 = stack_typing.clone();
        let ct_clone1 = continuation_typing.clone();
        let st_clone2 = stack_typing.clone();
        let ct_clone2 = continuation_typing.clone();
        let place_expression: PlaceExpression;
        let ref_annotation: ReferenceAnnotation;
        if let Expression::Ref(annotation, e) = self {
            place_expression = (*e).clone().try_into()?;
            ref_annotation = annotation;
        } else {
            panic!("Unexpected match");
        }
        let pe_clone = place_expression.clone();
        let ref_clone = ref_annotation.clone();

        TCheckOState::new_obj(
            move || {
                let stack_typing = st_clone1;
                let continuation_typing = ct_clone1;
                let region = stack_typing.get_region(ref_annotation.0.to_string())?;
                if !region.loans.is_empty() {
                    return Err(OxidizedError::NonemptyRegion(
                        ref_annotation.0.clone(),
                        region.loans.clone(),
                    ));
                }
                // TODO: rnic

                stack_typing.ownership_check(
                    &continuation_typing,
                    place_expression.clone(),
                    ref_annotation.1,
                )
            },
            move |loans: VecSet<Loan>| {
                let stack_typing = st_clone2;
                let continuation_typing = ct_clone2;
                let place_expression = pe_clone;
                let ref_annotation = ref_clone;
                let place_expression_type = err_if_dead(
                    stack_typing
                        .flat_compute_type(place_expression, ref_annotation.1)?
                        .clone(),
                )?;

                let ref_type = Type {
                    variable: None,
                    variant: TypeVariant::Reference(ReferenceType {
                        region_name: ref_annotation.0.to_string(),
                        ownership_qualifier: ref_annotation.1,
                        target_type: Box::new(place_expression_type),
                    }),
                    is_sized: Ternary::Yes,
                    is_dead: Ternary::No,
                };

                let region = stack_typing
                    .get_region(ref_annotation.0.to_string())?
                    .set_loans(loans);

                let test = stack_typing.set_region(ref_annotation.0.to_string(), region);
                Ok(StepEnvelope::new_tcfn_result(test, ref_type))
            },
            TCEnvStateCapture {
                stack_typing: stack_typing.clone(),
                continuation_typing,
            },
            "t_borrow".to_string(),
        )
    }

    pub fn t_letrgn(
        self,
        stack_typing: ConcreteTyping,
        continuation_typing: ConcreteTyping,
    ) -> StepResult {
        let st_clone = stack_typing.clone();
        let cont_clone = continuation_typing.clone();
        let st_clone2 = stack_typing.clone();
        TLetrgnState::new_obj(
            move || {
                let stack_typing = st_clone;
                if let Expression::Letrgn(region_names, inner_exp) = self {
                    stack_typing.check_conflicting_region_names(&region_names)?;
                    let scope = if let Some(region) = stack_typing.regions.last() {
                        region.scope + 1
                    } else {
                        0
                    };

                    let local_types = ConcreteTyping::new_with_regions(&region_names, scope);
                    inner_exp.typecheck(stack_typing.union(local_types), cont_clone)
                } else {
                    panic!("Unexpected error");
                }
            },
            move |result: TCFnResult| {
                let stack_typing = st_clone2;
                let result = result?;
                let env = result.0;
                let return_type = result.1;

                let new_stack_typing = ConcreteTyping {
                    regions: VecSet::new((env.regions[..stack_typing.regions.len()]).to_vec()),
                    types: VecSet::new((env.types[..stack_typing.types.len()]).to_vec()),
                };

                // Similar to one part of the WF-StackTyping rule. The accuracy of this compared to the paper is questionable.
                for region in new_stack_typing.regions.iter() {
                    for loan in region.loans.iter() {
                        match env.flat_compute_type_no_ord(loan.clone().into()) {
                            Ok(typ) => {
                                if typ.clone().is_dead != Ternary::No {
                                    return Err(OxidizedError::LifetimeError(
                                        typ,
                                        region.name.clone(),
                                    ));
                                }
                            }
                            Err(err) => return Err(err),
                        }
                    }
                }

                Ok(StepEnvelope::new_tcfn_result(new_stack_typing, return_type))
            },
            TCEnvStateCapture {
                stack_typing: stack_typing.clone(),
                continuation_typing: continuation_typing.clone(),
            },
            "t_letrgn".to_string(),
        )
    }

    fn t_assign(
        self,
        place: Place,
        stack_typing: ConcreteTyping,
        continuation_typing: ConcreteTyping,
    ) -> StepResult {
        if let Expression::Assign(_, e) = self {
            let st_clone = stack_typing.clone();
            let st_clone2 = stack_typing.clone();
            let ct_clone = continuation_typing.clone();
            let ct_clone2 = continuation_typing.clone();
            TAssignState::new_obj(
                move || e.typecheck(st_clone, ct_clone),
                move |gamma1: ConcreteTyping, return_type: Type| {
                    let place_type = gamma1.lookup_type(place.clone().into())?;
                    if !return_type.eq_unchecked_regions(&place_type) {
                        return Err(OxidizedError::MismatchedTypes {
                            expected: place_type,
                            found: return_type,
                        });
                    }

                    let gamma1_prime = gamma1.kill_rules(place.clone());

                    if let TypeVariant::Reference(assignment_ref_type) = &place_type.variant {
                        let r = &assignment_ref_type.region_name;
                        for (place_prime, typ) in gamma1_prime.explode().iter() {
                            if let TypeVariant::Reference(ref_type) = &typ.variant {
                                let r_prime = &ref_type.region_name;
                                if &place != place_prime && r == r_prime {
                                    return Err(OxidizedError::RegionMustBeUnique(
                                        r.clone(),
                                        place.clone(),
                                        st_clone2,
                                    ));
                                }
                            }
                        }
                    }

                    gamma1_prime.rewrite_regions(
                        return_type.clone(),
                        place_type.clone(),
                        RegionRewriteMode::Equals,
                    )?;

                    // FIXME: should be a check_fn like the CheckO states. assign can still be separate state.
                    if let Err(err) = gamma1_prime.o_safe_place(
                        &ct_clone2,
                        place,
                        OwnershipQualifier::Uniq,
                        &VecSet::new_empty(),
                    ) {
                        if place_type.is_dead != Ternary::Yes {
                            return Err(err);
                        }
                    }

                    let mut bound_type = return_type.clone();
                    bound_type.variable = place_type.clone().variable;

                    Ok(StepEnvelope::new_tcfn_result(
                        gamma1_prime.set_type(place_type.clone(), bound_type),
                        get_unit(),
                    ))
                },
                TCEnvStateCapture {
                    stack_typing: stack_typing.clone(),
                    continuation_typing: continuation_typing.clone(),
                },
                "t_assign".to_string(),
            )
        } else {
            panic!("Unexpected error");
        }
    }

    fn t_seq(
        self,
        stack_typing: ConcreteTyping,
        continuation_typing: ConcreteTyping,
    ) -> StepResult {
        if let Expression::Sequence(e1, e2) = self {
            if let Expression::Let { .. } = *e1 {
                e1.t_let(stack_typing, continuation_typing, *e2)
            } else {
                let st_clone = stack_typing.clone();
                let cont_clone = continuation_typing.clone();
                let cont_clone2 = continuation_typing.clone();
                TSeqState::new_obj(
                    move || e1.typecheck(st_clone, cont_clone),
                    move |gamma1: ConcreteTyping| {
                        e2.typecheck(
                            gamma1.gc_loans(continuation_typing.clone()),
                            continuation_typing.clone(),
                        )
                    },
                    TCEnvStateCapture {
                        stack_typing: stack_typing.clone(),
                        continuation_typing: cont_clone2,
                    },
                    "t_seq".to_string(),
                )
            }
        } else {
            panic!("Unexpected error");
        }
    }

    fn t_let(
        self,
        stack_typing: ConcreteTyping,
        continuation_typing: ConcreteTyping,
        e2: Expression,
    ) -> StepResult {
        if let Expression::Let {
            name,
            type_annotation,
            e: e1,
        } = self
        {
            let st_clone = stack_typing.clone();
            let st_clone2 = stack_typing.clone();
            let ct_clone = continuation_typing.clone();
            let ct_clone2 = continuation_typing.clone();
            TLetState::new_obj(
                move || e1.typecheck(st_clone, ct_clone),
                move |gamma1: ConcreteTyping, return_type: Type| {
                    let annotated_type: Type = type_annotation.clone().into();
                    if !return_type.eq_unchecked_regions(&annotated_type) {
                        return Err(OxidizedError::MismatchedTypes {
                            expected: annotated_type,
                            found: return_type,
                        });
                    }

                    for region in annotated_type.free_regions(&st_clone2) {
                        if !st_clone2.rnrb(region) {
                            return Err(OxidizedError::CannotLetBindReborrowedRegions(
                                annotated_type,
                            ));
                        }
                    }

                    let mut bound_type = annotated_type;
                    bound_type.variable = Some(name.to_string());
                    let mut gamma1_modified = gamma1.add_type(bound_type.clone());
                    gamma1_modified = gamma1_modified.rewrite_regions(
                        return_type,
                        bound_type.clone(),
                        RegionRewriteMode::Plus,
                    )?;

                    Ok(StepEnvelope::new_tcfn_result(gamma1_modified, bound_type))
                },
                |gamma1_modified: ConcreteTyping| {
                    e2.typecheck(gamma1_modified.gc_loans(ct_clone2.clone()), ct_clone2)
                },
                |gamma2: ConcreteTyping, return_type2: Type, bound_type: Type| {
                    let mut dead_bound_type = bound_type.clone();
                    dead_bound_type.is_dead = Ternary::Yes;

                    Ok(StepEnvelope::new_tcfn_result(
                        gamma2.set_type(bound_type, dead_bound_type),
                        return_type2,
                    ))
                },
                TCEnvStateCapture {
                    stack_typing: stack_typing.clone(),
                    continuation_typing: continuation_typing.clone(),
                },
                "t_let".to_string(),
            )
        } else {
            panic!("Unexpected error");
        }
    }
}

// TODO: well-formedness rules
impl ConcreteTyping {
    // Ownership Safety
    fn ownership_check(
        &self,
        continuation_typing: &Self,
        place_expression: PlaceExpression,
        ownership_qualifier: OwnershipQualifier,
    ) -> StepResult {
        self._ownership_check(
            continuation_typing,
            place_expression,
            ownership_qualifier,
            &VecSet::new_empty(),
        )
    }

    fn _ownership_check(
        &self,
        continuation_typing: &Self,
        place_expression: PlaceExpression,
        ownership_qualifier: OwnershipQualifier,
        reborrow_exclusion_list: &VecSet<Place>,
    ) -> StepResult {
        let tc = self.compute_type(place_expression.clone(), ownership_qualifier)?;
        let st_clone1 = self.clone();
        let st_clone2 = self.clone();
        let ct_clone1 = continuation_typing.clone();
        let ct_clone2 = continuation_typing.clone();
        OCState::new_obj(
            match tc {
                TypeComputation::DerefChain(entries) => {
                    OCTypeComputation::DerefChain(entries.into_iter())
                }
                TypeComputation::Place(entry) => OCTypeComputation::Place(entry),
            },
            move |entry: TypeComputationEntry, next_excl: &VecSet<Place>| {
                st_clone1.o_deref(
                    &ct_clone1,
                    ownership_qualifier,
                    next_excl,
                    entry.typ,
                    entry.place,
                )
            },
            move |entry: TypeComputationEntry, next_excl: &VecSet<Place>| {
                st_clone2.o_safe_place(&ct_clone2, entry.place, ownership_qualifier, next_excl)
            },
            TCEnvStateCapture {
                stack_typing: self.clone(),
                continuation_typing: continuation_typing.clone(),
            },
            reborrow_exclusion_list.clone(),
            "_ownership_check".to_string(),
        )
    }

    fn o_deref(
        &self,
        continuation_typing: &Self,
        ownership_qualifier: OwnershipQualifier,
        reborrow_exclusion_list: &VecSet<Place>,
        ref_type: Type,
        place: Place,
    ) -> StepResult {
        let st_clone = self.clone();
        let st_clone2 = self.clone();
        let st_clone3 = self.clone();
        let ct_clone = continuation_typing.clone();
        let ct_clone2 = continuation_typing.clone();
        let rb_excl_clone = reborrow_exclusion_list.clone();
        let place_clone = place.clone();
        let place_clone2 = place.clone();
        if let TypeVariant::Reference(reference_type) = ref_type.variant.clone() {
            ODerefState::new_obj(
                move || {
                    if ownership_qualifier > reference_type.ownership_qualifier {
                        return Err(OxidizedError::ViolatedOwnershipOrdering(reference_type));
                    }
                    let region = st_clone.get_region(reference_type.region_name)?;
                    let r_loans = region.loans;
                    let excl = VecSet::new(
                        r_loans
                            .iter()
                            .filter_map(|l| {
                                if l.is_reborrow {
                                    Some(l.place.clone())
                                } else {
                                    None
                                }
                            })
                            .collect::<Vec<Place>>(),
                    );
                    let new_excl_list = rb_excl_clone
                        .union(excl)
                        .union(VecSet::new(vec![place_clone.clone()]));

                    Ok(StepEnvelope::new_ocfn_result(r_loans, new_excl_list))
                },
                move |loan, new_excl_list| {
                    st_clone2._ownership_check(
                        &ct_clone,
                        loan.into(),
                        ownership_qualifier,
                        new_excl_list,
                    )
                },
                move |new_excl_list| {
                    let converted_place = place_clone2.clone().into();
                    // TODO: Figure out the condition about existence of a type in gamma but not theta. Not really sure what it means. Maybe not relevant until I have tuples.
                    let check_res = (|| {
                        for region in st_clone3.regions.union(ct_clone2.clone().regions) {
                            for loan in region.clone().loans {
                                if (ownership_qualifier == OwnershipQualifier::Uniq
                                    || loan.ownership_qualifier == OwnershipQualifier::Uniq)
                                    && Into::<PlaceExpression>::into(loan.place.clone())
                                        .overlaps(&converted_place)
                                {
                                    return Err(OxidizedError::UnsafePlace {
                                        place: place_clone2,
                                        ownership_qualifier: ownership_qualifier.to_string(),
                                        place_expression2: loan.place.into(),
                                        ownership_qualifier2: loan.ownership_qualifier.to_string(),
                                    });
                                }
                            }
                        }
                        Ok(())
                    })();

                    if let Err(err) = check_res {
                        for (place, typ) in st_clone3.explode() {
                            if let TypeVariant::Reference(_) = typ.variant {
                                if !new_excl_list.contains(&place) {
                                    return Err(err);
                                }
                            }
                        }
                    }

                    Ok(StepEnvelope::new_ocfn_result(
                        VecSet::new_empty(),
                        new_excl_list,
                    ))
                },
                ODerefStateCapture {
                    stack_typing: self.clone(),
                    continuation_typing: continuation_typing.clone(),
                    ref_type: ref_type.clone(),
                    place,
                    ownership_qualifier,
                    reborrow_exclusion_list: reborrow_exclusion_list.clone(),
                },
                "o_deref".to_string(),
            )
        } else {
            panic!("Unexpected match")
        }
    }

    fn o_safe_place(
        &self,
        continuation_typing: &Self,
        place: Place,
        ownership_qualifier: OwnershipQualifier,
        reborrow_exclusion_list: &VecSet<Place>,
    ) -> StepResult {
        let st_clone = self.clone();
        let ct_clone = continuation_typing.clone();
        let rb_excl_clone = reborrow_exclusion_list.clone();
        let place_clone = place.clone();
        let place_clone2 = place.clone();
        OSafePlaceState::new_obj(
            move || {
                let converted_place = place_clone.clone().into();
                let place_clone = place_clone.clone();
                // TODO: Figure out the condition about existence of a type in gamma but not theta. Not really sure what it means. Maybe not relevant until I have tuples.
                let check_res = (|| {
                    for region in st_clone.regions.union(ct_clone.regions) {
                        for loan in region.clone().loans {
                            if (ownership_qualifier == OwnershipQualifier::Uniq
                                || loan.ownership_qualifier == OwnershipQualifier::Uniq)
                                && Into::<PlaceExpression>::into(loan.place.clone())
                                    .overlaps(&converted_place)
                            {
                                return Err(OxidizedError::UnsafePlace {
                                    place: place_clone,
                                    ownership_qualifier: ownership_qualifier.to_string(),
                                    place_expression2: loan.place.into(),
                                    ownership_qualifier2: loan.ownership_qualifier.to_string(),
                                });
                            }
                        }
                    }
                    Ok(())
                })();

                if let Err(err) = check_res {
                    for (place, typ) in st_clone.explode() {
                        if let TypeVariant::Reference(_) = typ.variant {
                            if !rb_excl_clone.contains(&place) {
                                return Err(err);
                            }
                        }
                    }
                }

                Ok(StepEnvelope::new_ocfn_result(
                    VecSet::new(vec![Loan {
                        ownership_qualifier,
                        place: place_clone2,
                        is_reborrow: false,
                    }]),
                    VecSet::new_empty(),
                ))
            },
            OSafePlaceStateCapture {
                stack_typing: self.clone(),
                continuation_typing: continuation_typing.clone(),
                place,
                ownership_qualifier,
                reborrow_exclusion_list: reborrow_exclusion_list.clone(),
            },
            "o_safe_place".to_string(),
        )
    }

    // I can't think of how the continuation typing would be relevant in the rr or outlives rules but we'll see
    // Should rewriting empty the original region?  The paper doesn't seem to indicate so but...... we'll see :\
    // Region Rewriting
    fn rewrite_regions(
        &self,
        type1: Type,
        type2: Type,
        mode: RegionRewriteMode,
    ) -> Result<Self, OxidizedError> {
        // Region rewriting is reflexive
        if type1 == type2 {
            Ok(self.clone())
        } else {
            match (type1.variant, type2.variant) {
                (TypeVariant::Reference(r1), TypeVariant::Reference(r2)) => self.region_outlives(
                    // FIXME: probably just make the rr_reference method for this
                    self.get_region(r1.region_name)?,
                    self.get_region(r2.region_name)?,
                    mode,
                ),
                (TypeVariant::Base(_), TypeVariant::Base(_)) => Ok(self.clone()),
                _ => panic!("Unexpected error"),
            }
        }
    }

    // Outlives
    fn region_outlives(
        &self,
        region1: ConcreteRegion,
        region2: ConcreteRegion,
        mode: RegionRewriteMode,
    ) -> Result<Self, OxidizedError> {
        match mode {
            RegionRewriteMode::Plus => self.ol_combine_concrete(region1, region2),
            RegionRewriteMode::Equals => self.ol_check_concrete(region1, region2),
        }
    }

    fn ol_check_concrete(
        &self,
        region1: ConcreteRegion,
        region2: ConcreteRegion,
    ) -> Result<Self, OxidizedError> {
        if !(self.rnrb(region1.clone()) && self.rnrb(region2.clone())) {
            return Err(OxidizedError::ConcreteOutlivesError(
                region1.clone(),
                region2.clone(),
            ));
        }
        if !(self
            .regions
            .iter()
            .find(|r| r.name == region1.name)
            .unwrap()
            .scope
            <= self
                .regions
                .iter()
                .find(|r| r.name == region2.name)
                .unwrap()
                .scope)
        {
            return Err(OxidizedError::ConcreteOutlivesError(
                region1.clone(),
                region2.clone(),
            ));
        }

        Ok(self.clone())
    }

    // TODO: closure restriction rule
    fn ol_combine_concrete(
        &self,
        region1: ConcreteRegion,
        region2: ConcreteRegion,
    ) -> Result<Self, OxidizedError> {
        if !(self.rnrb(region1.clone()) && self.rnrb(region2.clone())) {
            return Err(OxidizedError::ConcreteOutlivesError(
                region1.clone(),
                region2.clone(),
            ));
        }
        if !(self
            .regions
            .iter()
            .find(|r| r.name == region1.name)
            .unwrap()
            .scope
            <= self
                .regions
                .iter()
                .find(|r| r.name == region2.name)
                .unwrap()
                .scope)
        {
            return Err(OxidizedError::ConcreteOutlivesError(
                region1.clone(),
                region2.clone(),
            ));
        }
        let new_loans = region1.loans.union(region2.clone().loans);
        let mut new_r2 = region2.clone();
        new_r2.loans = new_loans;

        Ok(self.set_region(region2.clone().name, new_r2))
    }
}
